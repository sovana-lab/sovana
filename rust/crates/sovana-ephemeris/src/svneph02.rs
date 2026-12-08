//! Zero-copy reader and Clenshaw Chebyshev evaluator for compiled `SVNEPH02` binaries.

use crate::reduction::SsbProvider;
use crate::{BodyId, EphemerisError};
use sha2::{Digest, Sha256};
use std::borrow::Cow;

const MAGIC_V2: &[u8; 8] = b"SVNEPH02";
const HEADER_LEN: usize = 32;
const DIR_ENTRY_LEN: usize = 40;
const TRAILER_LEN: usize = 32;
const EXPECTED_BODIES: usize = 16;

/// DE440 Earth/Moon mass ratio.
pub const EMRAT: f64 = 81.300_568_221_497_22;

#[derive(Debug, Clone)]
struct DirectoryEntry {
    body_code: u16,
    degree: u16,
    num_granules: u32,
    granule_stride: u32,
    widths: Vec<u8>,
    scales: Vec<f64>,
    data_offset: usize,
    jd_start: f64,
    granule_days: f64,
    axis_stride: usize,
}

/// Pure synchronous `SVNEPH02` reader backed by a borrowed or owned byte buffer.
pub struct Svneph02Kernel<'a> {
    data: Cow<'a, [u8]>,
    pub jd_start: f64,
    pub jd_end: f64,
    entries: Vec<DirectoryEntry>,
}

impl Svneph02Kernel<'static> {
    /// Construct an owned `'static` `SVNEPH02` reader from `Vec<u8>`.
    pub fn from_owned(bytes: Vec<u8>) -> Result<Self, EphemerisError> {
        Self::from_cow(Cow::Owned(bytes))
    }
}

impl<'a> Svneph02Kernel<'a> {
    /// Validate header, directory bounds, and EOF SHA-256 checksum trailer without allocation copies.
    pub fn from_bytes(bytes: &'a [u8]) -> Result<Self, EphemerisError> {
        Self::from_cow(Cow::Borrowed(bytes))
    }

    fn from_cow(data: Cow<'a, [u8]>) -> Result<Self, EphemerisError> {
        let bytes: &[u8] = data.as_ref();
        if bytes.len() < HEADER_LEN + DIR_ENTRY_LEN + TRAILER_LEN {
            return Err(EphemerisError::InvalidHeader(
                "SVNEPH02 buffer shorter than minimum size".into(),
            ));
        }
        if &bytes[..8] != MAGIC_V2 {
            return Err(EphemerisError::InvalidHeader(
                "SVNEPH02 magic header mismatch".into(),
            ));
        }
        let version = read_u16_le(bytes, 8)?;
        if version != 2 {
            return Err(EphemerisError::InvalidHeader(format!(
                "unsupported SVNEPH02 version: {version}"
            )));
        }
        let body_count = usize::from(read_u16_le(bytes, 10)?);
        if body_count != EXPECTED_BODIES {
            return Err(EphemerisError::InvalidHeader(format!(
                "expected {EXPECTED_BODIES} bodies, got {body_count}"
            )));
        }
        let jd_start = read_f64_le(bytes, 16)?;
        let jd_end = read_f64_le(bytes, 24)?;
        if !jd_start.is_finite() || !jd_end.is_finite() || jd_end <= jd_start {
            return Err(EphemerisError::InvalidHeader(
                "invalid JD range in SVNEPH02 header".into(),
            ));
        }

        let payload_len = bytes.len() - TRAILER_LEN;
        let expected_hash = &bytes[payload_len..];
        let actual_hash = Sha256::digest(&bytes[..payload_len]);
        if actual_hash.as_slice() != expected_hash {
            return Err(EphemerisError::CorruptChecksum);
        }

        let dir_end = HEADER_LEN + body_count * DIR_ENTRY_LEN;
        if dir_end > payload_len {
            return Err(EphemerisError::InvalidHeader(
                "SVNEPH02 directory exceeds payload".into(),
            ));
        }

        let mut entries = Vec::with_capacity(body_count);
        for i in 0..body_count {
            let off = HEADER_LEN + i * DIR_ENTRY_LEN;
            let body_code = read_u16_le(bytes, off)?;
            let degree = read_u16_le(bytes, off + 2)?;
            let num_granules = read_u32_le(bytes, off + 4)?;
            let granule_stride = read_u32_le(bytes, off + 8)?;
            let widths_off = read_u32_le(bytes, off + 12)? as usize;
            let scales_off = read_u32_le(bytes, off + 16)? as usize;
            let data_offset = read_u32_le(bytes, off + 20)? as usize;
            let b_jd_start = read_f64_le(bytes, off + 24)?;
            let granule_days = read_f64_le(bytes, off + 32)?;

            let n_coeff = usize::from(degree) + 1;
            if widths_off + n_coeff > payload_len || scales_off + n_coeff * 8 > payload_len {
                return Err(EphemerisError::InvalidHeader(format!(
                    "widths/scales table out of bounds for body {body_code}"
                )));
            }
            let widths = bytes[widths_off..widths_off + n_coeff].to_vec();
            let mut axis_stride = 0usize;
            for &w in &widths {
                if !(1..=4).contains(&w) {
                    return Err(EphemerisError::InvalidHeader(format!(
                        "invalid quantization byte width {w} for body {body_code}"
                    )));
                }
                axis_stride += usize::from(w);
            }
            if axis_stride * 3 != granule_stride as usize || granule_days <= 0.0 {
                return Err(EphemerisError::InvalidHeader(format!(
                    "stride/span invariant failed for body {body_code}"
                )));
            }
            let data_bytes = (num_granules as usize)
                .checked_mul(granule_stride as usize)
                .ok_or_else(|| EphemerisError::InvalidHeader("data length overflow".into()))?;
            if data_offset + data_bytes > payload_len {
                return Err(EphemerisError::InvalidHeader(format!(
                    "granule data out of bounds for body {body_code}"
                )));
            }

            let mut scales = Vec::with_capacity(n_coeff);
            for j in 0..n_coeff {
                scales.push(read_f64_le(bytes, scales_off + j * 8)?);
            }

            entries.push(DirectoryEntry {
                body_code,
                degree,
                num_granules,
                granule_stride,
                widths,
                scales,
                data_offset,
                jd_start: b_jd_start,
                granule_days,
                axis_stride,
            });
        }

        entries.sort_by_key(|e| e.body_code);
        Ok(Self {
            data,
            jd_start,
            jd_end,
            entries,
        })
    }

    /// True if `jd_tt` falls strictly inside the compiled `SVNEPH02` coverage window.
    #[inline]
    pub fn contains_jd(&self, jd_tt: f64) -> bool {
        jd_tt.is_finite() && jd_tt >= self.jd_start && jd_tt <= self.jd_end
    }

    /// Evaluate stored body `code` (`0..=15`) returning `(pos_au, vel_au_per_day)`.
    pub fn eval_code(&self, code: u16, jd_tt: f64) -> Result<([f64; 3], [f64; 3]), EphemerisError> {
        if !self.contains_jd(jd_tt) {
            return Err(EphemerisError::OutOfRange(jd_tt));
        }
        let idx = self
            .entries
            .binary_search_by_key(&code, |e| e.body_code)
            .map_err(|_| EphemerisError::UnsupportedBody(format!("SVNEPH02 code {code}")))?;
        let e = &self.entries[idx];

        let rel = jd_tt - e.jd_start;
        let max_g = e.num_granules as usize - 1;
        let g = (rel / e.granule_days).floor().clamp(0.0, max_g as f64) as usize;
        let t0 = e.jd_start + (g as f64) * e.granule_days;
        let th = 0.5 * e.granule_days;
        let tm = t0 + th;
        let u = (jd_tt - tm) / th;

        let deg = usize::from(e.degree);
        let base = e.data_offset + g * (e.granule_stride as usize);
        let mut pos = [0.0_f64; 3];
        let mut vel = [0.0_f64; 3];

        // Support up to degree 31 without heap allocation on hot path
        let mut coeffs = [0.0_f64; 32];
        if deg >= coeffs.len() {
            return Err(EphemerisError::InvalidHeader("Chebyshev degree exceeds 31".into()));
        }

        for axis in 0..3 {
            let mut off = base + axis * e.axis_stride;
            for (j, slot) in coeffs.iter_mut().enumerate().take(deg + 1) {
                let w = e.widths[j];
                let q = decode_signed_le(&self.data, off, w);
                *slot = (q as f64) * e.scales[j];
                off += usize::from(w);
            }

            let mut b1 = 0.0_f64;
            let mut b2 = 0.0_f64;
            let mut d1 = 0.0_f64;
            let mut d2 = 0.0_f64;
            for j in (1..=deg).rev() {
                let b0 = 2.0 * u * b1 - b2 + coeffs[j];
                let d0 = 2.0 * b1 + 2.0 * u * d1 - d2;
                b2 = b1;
                b1 = b0;
                d2 = d1;
                d1 = d0;
            }
            pos[axis] = u * b1 - b2 + coeffs[0];
            vel[axis] = (b1 + u * d1 - d2) / th;
        }

        Ok((pos, vel))
    }
}

impl<'a> SsbProvider for Svneph02Kernel<'a> {
    fn earth_ssb(&self, jd_tt: f64) -> Option<([f64; 3], [f64; 3])> {
        let (p_emb, v_emb) = self.eval_code(0, jd_tt).ok()?;
        let (p_mg, v_mg) = self.eval_code(1, jd_tt).ok()?;
        let inv = 1.0 / (1.0 + EMRAT);
        Some((
            [
                p_emb[0] - p_mg[0] * inv,
                p_emb[1] - p_mg[1] * inv,
                p_emb[2] - p_mg[2] * inv,
            ],
            [
                v_emb[0] - v_mg[0] * inv,
                v_emb[1] - v_mg[1] * inv,
                v_emb[2] - v_mg[2] * inv,
            ],
        ))
    }

    fn sun_ssb(&self, jd_tt: f64) -> Option<([f64; 3], [f64; 3])> {
        self.eval_code(2, jd_tt).ok()
    }

    fn moon_geo(&self, jd_tt: f64) -> Option<([f64; 3], [f64; 3])> {
        self.eval_code(1, jd_tt).ok()
    }

    fn body_ssb(&self, body: BodyId, jd_tt: f64) -> Option<([f64; 3], [f64; 3])> {
        if body == BodyId::Moon {
            let (pe, ve) = self.earth_ssb(jd_tt)?;
            let (pm, vm) = self.eval_code(1, jd_tt).ok()?;
            return Some((
                [pe[0] + pm[0], pe[1] + pm[1], pe[2] + pm[2]],
                [ve[0] + vm[0], ve[1] + vm[1], ve[2] + vm[2]],
            ));
        }
        let code = match body {
            BodyId::Sun => 2,
            BodyId::Mercury => 3,
            BodyId::Venus => 4,
            BodyId::Mars => 5,
            BodyId::Jupiter => 6,
            BodyId::Saturn => 7,
            BodyId::Uranus => 8,
            BodyId::Neptune => 9,
            BodyId::Pluto => 10,
            BodyId::Chiron => 11,
            BodyId::Ceres => 12,
            BodyId::Pallas => 13,
            BodyId::Juno => 14,
            BodyId::Vesta => 15,
            BodyId::Moon
            | BodyId::MeanNorthNode
            | BodyId::TrueNorthNode
            | BodyId::MeanLilith
            | BodyId::TrueLilith => return None,
        };
        self.eval_code(code, jd_tt).ok()
    }
}

#[inline]
fn read_u16_le(buf: &[u8], off: usize) -> Result<u16, EphemerisError> {
    let slice: [u8; 2] = buf
        .get(off..off + 2)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| EphemerisError::InvalidHeader("truncated u16".into()))?;
    Ok(u16::from_le_bytes(slice))
}

#[inline]
fn read_u32_le(buf: &[u8], off: usize) -> Result<u32, EphemerisError> {
    let slice: [u8; 4] = buf
        .get(off..off + 4)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| EphemerisError::InvalidHeader("truncated u32".into()))?;
    Ok(u32::from_le_bytes(slice))
}

#[inline]
fn read_f64_le(buf: &[u8], off: usize) -> Result<f64, EphemerisError> {
    let slice: [u8; 8] = buf
        .get(off..off + 8)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| EphemerisError::InvalidHeader("truncated f64".into()))?;
    Ok(f64::from_le_bytes(slice))
}

#[inline]
fn decode_signed_le(buf: &[u8], off: usize, width: u8) -> i32 {
    match width {
        1 => i32::from(buf[off] as i8),
        2 => i32::from(i16::from_le_bytes([buf[off], buf[off + 1]])),
        3 => {
            let v = i32::from(buf[off])
                | (i32::from(buf[off + 1]) << 8)
                | (i32::from(buf[off + 2]) << 16);
            (v << 8) >> 8
        }
        4 => i32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]),
        _ => 0,
    }
}
