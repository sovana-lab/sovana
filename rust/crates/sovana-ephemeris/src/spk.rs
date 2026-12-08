//! Clean-room NASA NAIF DAF/SPK Type 2 binary reader over an immutable byte slice (`&'a [u8]`).
//!
//! Follows the public-domain NASA NAIF SPICE DAF/SPK binary specification supporting
//! both `LTL-IEEE` and `BIG-IEEE` encodings directly in zero-dependency synchronous Rust.

use crate::reduction::SsbProvider;
use crate::time::{JD_J2000, SEC_PER_DAY};
use crate::{BodyId, EphemerisError};
use std::borrow::Cow;

const DAF_RECORD_BYTES: usize = 1024;
const AU_KM: f64 = 149_597_870.7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Endian {
    Little,
    Big,
}

#[derive(Debug, Clone)]
struct SpkType2Segment {
    start_et: f64,
    end_et: f64,
    target: i32,
    center: i32,
    init_et: f64,
    intlen_sec: f64,
    rsize: usize,
    n_records: usize,
    coeff_count: usize,
    data_start_word: usize, // 0-based f64 word index in file
}

/// Pure synchronous NASA NAIF DAF/SPK Type 2 reader backed by a borrowed or owned byte buffer.
pub struct SpkType2Kernel<'a> {
    data: Cow<'a, [u8]>,
    endian: Endian,
    segments: Vec<SpkType2Segment>,
}

impl SpkType2Kernel<'static> {
    /// Construct an owned `'static` `SpkType2Kernel` from `Vec<u8>`.
    pub fn from_owned(bytes: Vec<u8>) -> Result<Self, EphemerisError> {
        Self::from_cow(Cow::Owned(bytes))
    }
}

impl<'a> SpkType2Kernel<'a> {
    /// Parse a DAF/SPK binary from memory and index all Type 2 segments.
    pub fn from_bytes(bytes: &'a [u8]) -> Result<Self, EphemerisError> {
        Self::from_cow(Cow::Borrowed(bytes))
    }

    fn from_cow(data: Cow<'a, [u8]>) -> Result<Self, EphemerisError> {
        let bytes: &[u8] = data.as_ref();
        if bytes.len() < DAF_RECORD_BYTES * 2 {
            return Err(EphemerisError::InvalidSpk("DAF buffer too small".into()));
        }
        let idw = bytes.get(0..8).unwrap_or_default();
        if !idw.starts_with(b"DAF/SPK") {
            return Err(EphemerisError::InvalidSpk(
                "file header is not DAF/SPK".into(),
            ));
        }

        let locfmt = bytes.get(88..96).unwrap_or_default();
        let endian = if locfmt.starts_with(b"LTL-IEEE") {
            Endian::Little
        } else if locfmt.starts_with(b"BIG-IEEE") {
            Endian::Big
        } else {
            return Err(EphemerisError::InvalidSpk(
                "unsupported DAF binary format (requires LTL-IEEE or BIG-IEEE)".into(),
            ));
        };

        let nd = read_i32(bytes, 8, endian)?;
        let ni = read_i32(bytes, 12, endian)?;
        if nd != 2 || ni != 6 {
            return Err(EphemerisError::InvalidSpk(format!(
                "expected DAF SPK (ND=2, NI=6), got ({nd}, {ni})"
            )));
        }

        let fward = read_i32(bytes, 76, endian)?;
        if fward < 1 {
            return Err(EphemerisError::InvalidSpk("invalid DAF FWARD pointer".into()));
        }

        let summary_floats = (nd as usize) + (ni as usize).div_ceil(2); // 2 + 3 = 5 f64s = 40 bytes
        let summary_bytes = summary_floats * 8;

        let mut segments = Vec::new();
        let mut rec_idx = fward as usize;
        let mut visited_guard = 0usize;

        while rec_idx != 0 {
            visited_guard += 1;
            if visited_guard > 4096 {
                return Err(EphemerisError::InvalidSpk(
                    "DAF summary record cycle detected".into(),
                ));
            }
            let rec_off = (rec_idx - 1) * DAF_RECORD_BYTES;
            if rec_off + DAF_RECORD_BYTES > bytes.len() {
                return Err(EphemerisError::InvalidSpk(
                    "DAF summary record beyond EOF".into(),
                ));
            }

            let next_rec = read_f64(bytes, rec_off, endian)? as usize;
            let nsum = read_f64(bytes, rec_off + 16, endian)? as usize;

            for i in 0..nsum {
                let s_off = rec_off + 24 + i * summary_bytes;
                if s_off + summary_bytes > rec_off + DAF_RECORD_BYTES {
                    break;
                }
                let start_et = read_f64(bytes, s_off, endian)?;
                let end_et = read_f64(bytes, s_off + 8, endian)?;
                let target = read_i32(bytes, s_off + 16, endian)?;
                let center = read_i32(bytes, s_off + 20, endian)?;
                let _frame = read_i32(bytes, s_off + 24, endian)?;
                let data_type = read_i32(bytes, s_off + 28, endian)?;
                let initial_addr = read_i32(bytes, s_off + 32, endian)?; // 1-based word
                let final_addr = read_i32(bytes, s_off + 36, endian)?;

                if data_type != 2 {
                    continue;
                }
                if initial_addr < 1 || final_addr < initial_addr + 4 {
                    continue;
                }
                let end_word = final_addr as usize;
                if end_word * 8 > bytes.len() {
                    return Err(EphemerisError::InvalidSpk(
                        "SPK Type 2 segment extends past EOF".into(),
                    ));
                }

                let tail_off = (end_word - 4) * 8;
                let init_et = read_f64(bytes, tail_off, endian)?;
                let intlen_sec = read_f64(bytes, tail_off + 8, endian)?;
                let rsize = read_f64(bytes, tail_off + 16, endian)? as usize;
                let n_records = read_f64(bytes, tail_off + 24, endian)? as usize;

                if rsize < 5 || !(rsize - 2).is_multiple_of(3) || intlen_sec <= 0.0 || n_records == 0 {
                    continue;
                }
                let coeff_count = (rsize - 2) / 3;
                let data_start_word = (initial_addr - 1) as usize;
                let needed_words = n_records * rsize + 4;
                if data_start_word + needed_words > end_word {
                    return Err(EphemerisError::InvalidSpk(
                        "SPK Type 2 record array size mismatch".into(),
                    ));
                }

                segments.push(SpkType2Segment {
                    start_et,
                    end_et,
                    target,
                    center,
                    init_et,
                    intlen_sec,
                    rsize,
                    n_records,
                    coeff_count,
                    data_start_word,
                });
            }

            rec_idx = next_rec;
        }

        if segments.is_empty() {
            return Err(EphemerisError::InvalidSpk(
                "no SPK Type 2 segments found".into(),
            ));
        }

        Ok(Self {
            data,
            endian,
            segments,
        })
    }

    /// Number of indexed SPK Type 2 segments.
    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    /// Evaluate exact SPK Type 2 segment `(center -> target)` at `jd_tt` returning `(AU, AU/day)`.
    pub fn evaluate_pair(&self, center: i32, target: i32, jd_tt: f64) -> Option<([f64; 3], [f64; 3])> {
        let et = (jd_tt - JD_J2000) * SEC_PER_DAY;
        let seg = self
            .segments
            .iter()
            .rfind(|s| s.center == center && s.target == target && et >= s.start_et - 1e-6 && et <= s.end_et + 1e-6)?;

        let mut rec_idx = ((et - seg.init_et) / seg.intlen_sec).floor() as isize;
        if rec_idx == seg.n_records as isize {
            rec_idx -= 1;
        }
        if rec_idx < 0 || rec_idx >= seg.n_records as isize {
            return None;
        }

        let rec_word = seg.data_start_word + (rec_idx as usize) * seg.rsize;
        let rec_byte = rec_word * 8;
        let mid_sec = read_f64(&self.data, rec_byte, self.endian).ok()?;
        let radius_sec = read_f64(&self.data, rec_byte + 8, self.endian).ok()?;
        let u = (et - mid_sec) / radius_sec;
        let deg = seg.coeff_count - 1;

        let mut coeffs = [0.0_f64; 32];
        if seg.coeff_count > coeffs.len() {
            return None;
        }

        let mut pos_au = [0.0_f64; 3];
        let mut vel_au_day = [0.0_f64; 3];
        for axis in 0..3 {
            let axis_off = rec_byte + (2 + axis * seg.coeff_count) * 8;
            for (j, slot) in coeffs.iter_mut().enumerate().take(seg.coeff_count) {
                *slot = read_f64(&self.data, axis_off + j * 8, self.endian).ok()?;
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
            let pos_km = u * b1 - b2 + coeffs[0];
            let vel_km_s = (b1 + u * d1 - d2) / radius_sec;
            pos_au[axis] = pos_km / AU_KM;
            vel_au_day[axis] = (vel_km_s * SEC_PER_DAY) / AU_KM;
        }

        Some((pos_au, vel_au_day))
    }
}

impl<'a> SsbProvider for SpkType2Kernel<'a> {
    fn earth_ssb(&self, jd_tt: f64) -> Option<([f64; 3], [f64; 3])> {
        let (p03, v03) = self.evaluate_pair(0, 3, jd_tt)?;
        let (p39, v39) = self.evaluate_pair(3, 399, jd_tt)?;
        Some((add3(p03, p39), add3(v03, v39)))
    }

    fn sun_ssb(&self, jd_tt: f64) -> Option<([f64; 3], [f64; 3])> {
        self.evaluate_pair(0, 10, jd_tt)
    }

    fn moon_geo(&self, jd_tt: f64) -> Option<([f64; 3], [f64; 3])> {
        let (p_m, v_m) = self.evaluate_pair(3, 301, jd_tt)?;
        let (p_e, v_e) = self.evaluate_pair(3, 399, jd_tt)?;
        Some((sub3(p_m, p_e), sub3(v_m, v_e)))
    }

    fn body_ssb(&self, body: BodyId, jd_tt: f64) -> Option<([f64; 3], [f64; 3])> {
        match body {
            BodyId::Sun => self.evaluate_pair(0, 10, jd_tt),
            BodyId::Moon => {
                let (p03, v03) = self.evaluate_pair(0, 3, jd_tt)?;
                let (p31, v31) = self.evaluate_pair(3, 301, jd_tt)?;
                Some((add3(p03, p31), add3(v03, v31)))
            }
            BodyId::Mercury => {
                let (p01, v01) = self.evaluate_pair(0, 1, jd_tt)?;
                if let Some((p19, v19)) = self.evaluate_pair(1, 199, jd_tt) {
                    Some((add3(p01, p19), add3(v01, v19)))
                } else {
                    Some((p01, v01))
                }
            }
            BodyId::Venus => {
                let (p02, v02) = self.evaluate_pair(0, 2, jd_tt)?;
                if let Some((p29, v29)) = self.evaluate_pair(2, 299, jd_tt) {
                    Some((add3(p02, p29), add3(v02, v29)))
                } else {
                    Some((p02, v02))
                }
            }
            BodyId::Mars => self.evaluate_pair(0, 4, jd_tt),
            BodyId::Jupiter => self.evaluate_pair(0, 5, jd_tt),
            BodyId::Saturn => self.evaluate_pair(0, 6, jd_tt),
            BodyId::Uranus => self.evaluate_pair(0, 7, jd_tt),
            BodyId::Neptune => self.evaluate_pair(0, 8, jd_tt),
            BodyId::Pluto => self.evaluate_pair(0, 9, jd_tt),
            BodyId::Chiron | BodyId::Ceres | BodyId::Pallas | BodyId::Juno | BodyId::Vesta => {
                let target = match body {
                    BodyId::Chiron => 20_002_060,
                    BodyId::Ceres => 20_000_001,
                    BodyId::Pallas => 20_000_002,
                    BodyId::Juno => 20_000_003,
                    BodyId::Vesta => 20_000_004,
                    _ => unreachable!(),
                };
                if let Some(pair) = self.evaluate_pair(0, target, jd_tt) {
                    Some(pair)
                } else if let (Some((ph, vh)), Some((ps, vs))) =
                    (self.evaluate_pair(10, target, jd_tt), self.evaluate_pair(0, 10, jd_tt))
                {
                    Some((add3(ph, ps), add3(vh, vs)))
                } else {
                    None
                }
            }
            BodyId::MeanNorthNode
            | BodyId::TrueNorthNode
            | BodyId::MeanLilith
            | BodyId::TrueLilith => None,
        }
    }
}

#[inline]
fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn read_i32(buf: &[u8], off: usize, endian: Endian) -> Result<i32, EphemerisError> {
    let s: [u8; 4] = buf
        .get(off..off + 4)
        .and_then(|v| v.try_into().ok())
        .ok_or_else(|| EphemerisError::InvalidSpk("truncated i32".into()))?;
    Ok(match endian {
        Endian::Little => i32::from_le_bytes(s),
        Endian::Big => i32::from_be_bytes(s),
    })
}

#[inline]
fn read_f64(buf: &[u8], off: usize, endian: Endian) -> Result<f64, EphemerisError> {
    let s: [u8; 8] = buf
        .get(off..off + 8)
        .and_then(|v| v.try_into().ok())
        .ok_or_else(|| EphemerisError::InvalidSpk("truncated f64".into()))?;
    Ok(match endian {
        Endian::Little => f64::from_le_bytes(s),
        Endian::Big => f64::from_be_bytes(s),
    })
}
