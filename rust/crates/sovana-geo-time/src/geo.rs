//! Bi-temporal Vietnam GIS (`63 <-> 34` provinces under Resolution 202/2025/QH15,
//! 696 districts, 24 special zones, 26 historical aliases, and WGS-84 coordinates).

use crate::ephemeris::js_round;
use crate::jcs::format_js_f64;
use crate::types::{
    DistrictLegacy, GeoDataset, HistoricalAlias, LocationMatchedBy, LocationQuery,
    ProvinceLegacy63, ProvincePost2025, ResolvedLocation, SpecialZone, VietnamTzZone,
};
use std::collections::HashMap;
use unicode_normalization::UnicodeNormalization;

#[inline]
pub(crate) fn has_control_char(text: &str) -> bool {
    text.bytes().any(|b| b < 32 || b == 127)
}

/// Strip Vietnamese diacritics and special `đ`/`Đ` characters matching TS `stripAccents`.
pub fn strip_accents(text: &str) -> String {
    let mut pre = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            'đ' => pre.push('d'),
            'Đ' => pre.push('D'),
            _ => pre.push(ch),
        }
    }
    let stripped: String = pre
        .nfd()
        .filter(|&c| !('\u{0300}'..='\u{036f}').contains(&c))
        .collect();
    stripped.nfc().collect()
}

fn replace_word_qui_to_quy(s: &str) -> String {
    #[inline]
    fn is_word_byte(b: u8) -> bool {
        b.is_ascii_alphanumeric() || b == b'_'
    }

    let bytes = s.as_bytes();
    if bytes.len() < 3 {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if i + 3 <= bytes.len() && &bytes[i..i + 3] == b"qui" {
            let left_ok = i == 0 || !is_word_byte(bytes[i - 1]);
            let right_ok = i + 3 == bytes.len() || !is_word_byte(bytes[i + 3]);
            if left_ok && right_ok {
                out.push_str("quy");
                i += 3;
                continue;
            }
        }
        let ch = s[i..].chars().next().expect("valid UTF-8 char");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn collapse_whitespace_trim(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for word in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// Normalize a Vietnam administrative query key matching TS `normalizeSearchKey`.
pub fn normalize_search_key(text: &str, strip_admin_prefix: bool) -> String {
    let lower = strip_accents(text).to_lowercase();
    let mut replaced = String::with_capacity(lower.len());
    for ch in lower.chars() {
        if matches!(ch, '-' | '_' | '/' | ',' | '.' | '(' | ')') {
            replaced.push(' ');
        } else {
            replaced.push(ch);
        }
    }
    let mut s = collapse_whitespace_trim(&replaced);
    if strip_admin_prefix {
        for pfx in [
            "thanh pho ",
            "thi xa ",
            "tinh ",
            "quan ",
            "huyen ",
            "tp ",
            "tx ",
        ] {
            if let Some(rest) = s.strip_prefix(pfx) {
                s = rest.trim().to_string();
                break;
            }
        }
    }
    let quy = replace_word_qui_to_quy(&s);
    collapse_whitespace_trim(&quy)
}

fn validate_wgs84_coords(lat: Option<f64>, lon: Option<f64>) -> Result<(f64, f64), String> {
    match (lat, lon) {
        (Some(la), Some(lo))
            if la.is_finite()
                && (-90.0..=90.0).contains(&la)
                && lo.is_finite()
                && (-180.0..=180.0).contains(&lo) =>
        {
            Ok((
                if la == 0.0 { 0.0 } else { la },
                if lo == 0.0 { 0.0 } else { lo },
            ))
        }
        _ => Err(
            "Location coordinates must be finite WGS-84 numbers (lat in [-90, 90], lon in [-180, 180])"
                .to_string(),
        ),
    }
}

fn make_coords(lat: f64, lon: f64) -> (i64, i64, f64, f64) {
    let lat_micro_deg = js_round(lat * 1_000_000.0);
    let lon_micro_deg = js_round(lon * 1_000_000.0);
    (
        lat_micro_deg,
        lon_micro_deg,
        (lat_micro_deg as f64) / 1_000_000.0,
        (lon_micro_deg as f64) / 1_000_000.0,
    )
}

#[derive(Debug, Clone)]
struct IndexedDistrict {
    order: usize,
    dist_idx: usize,
    full_key: String,
    prov_63_key: String,
    post_2025_key: String,
}

/// Pre-indexed bi-temporal Vietnam GIS store built from JSON bytes.
#[derive(Debug, Clone)]
pub struct GeoIndex {
    dataset: GeoDataset,
    p34_by_id: HashMap<String, usize>,
    p34_by_key: HashMap<String, usize>,
    p63_by_code: HashMap<String, usize>,
    p63_by_key: HashMap<String, usize>,
    sz_by_key: HashMap<String, usize>,
    dist_by_code: HashMap<String, IndexedDistrict>,
    dist_by_full_key: HashMap<String, Vec<IndexedDistrict>>,
    dist_by_key: HashMap<String, Vec<IndexedDistrict>>,
    alias_by_key: HashMap<String, usize>,
}

fn add_to_bucket(
    map: &mut HashMap<String, Vec<IndexedDistrict>>,
    key: String,
    item: IndexedDistrict,
) {
    let arr = map.entry(key).or_default();
    if !arr.iter().any(|existing| existing.order == item.order) {
        arr.push(item);
    }
}

impl GeoIndex {
    /// Parse and index `vn_bi_temporal_geo.json` bytes with zero filesystem I/O.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, String> {
        let dataset: GeoDataset = serde_json::from_slice(bytes)
            .map_err(|e| format!("Failed to parse GeoDataset JSON: {e}"))?;

        let mut p34_by_id = HashMap::new();
        let mut p34_by_key = HashMap::new();
        for (i, p) in dataset.provinces_post_2025.iter().enumerate() {
            p34_by_id.insert(p.id.clone(), i);
            for k in [
                normalize_search_key(&p.short_name, true),
                normalize_search_key(&p.name, true),
            ] {
                p34_by_key.entry(k).or_insert(i);
            }
        }

        let mut p63_by_code = HashMap::new();
        let mut p63_by_key = HashMap::new();
        for (i, p) in dataset.provinces_legacy_63.iter().enumerate() {
            p63_by_code.insert(p.code.clone(), i);
            for k in [
                normalize_search_key(&p.short_name, true),
                normalize_search_key(&p.name, true),
            ] {
                p63_by_key.entry(k).or_insert(i);
            }
        }

        let mut sz_by_key = HashMap::new();
        for (i, sz) in dataset.special_zones.iter().enumerate() {
            for k in [
                sz.id.clone(),
                normalize_search_key(&sz.short_name, true),
                normalize_search_key(&sz.name, true),
                normalize_search_key(&sz.name, false),
            ] {
                sz_by_key.entry(k).or_insert(i);
            }
        }

        let mut dist_by_code = HashMap::new();
        let mut dist_by_full_key = HashMap::new();
        let mut dist_by_key = HashMap::new();
        for (i, dist) in dataset.districts_legacy.iter().enumerate() {
            let full_key = normalize_search_key(&dist.name, false);
            let short_key = normalize_search_key(&dist.name, true);
            let item = IndexedDistrict {
                order: i,
                dist_idx: i,
                full_key: full_key.clone(),
                prov_63_key: normalize_search_key(&dist.province_63_name, true),
                post_2025_key: normalize_search_key(&dist.post_2025_name, true),
            };
            dist_by_code.insert(dist.code.clone(), item.clone());
            add_to_bucket(&mut dist_by_full_key, full_key, item.clone());
            add_to_bucket(&mut dist_by_key, short_key, item);
        }

        let mut alias_by_key = HashMap::new();
        for (i, alias) in dataset.historical_aliases.iter().enumerate() {
            let names = std::iter::once(alias.name.as_str())
                .chain(alias.aliases.iter().map(|s| s.as_str()));
            for n in names {
                for k in [
                    normalize_search_key(n, true),
                    normalize_search_key(n, false),
                ] {
                    alias_by_key.entry(k).or_insert(i);
                }
            }
        }

        Ok(Self {
            dataset,
            p34_by_id,
            p34_by_key,
            p63_by_code,
            p63_by_key,
            sz_by_key,
            dist_by_code,
            dist_by_full_key,
            dist_by_key,
            alias_by_key,
        })
    }

    /// Return underlying parsed `GeoDataset`.
    pub fn dataset(&self) -> &GeoDataset {
        &self.dataset
    }

    /// List all 34 post-2025 provinces/cities.
    pub fn list_provinces_34(&self) -> &[ProvincePost2025] {
        &self.dataset.provinces_post_2025
    }

    /// List all 63 legacy provinces/cities.
    pub fn list_provinces_63(&self) -> &[ProvinceLegacy63] {
        &self.dataset.provinces_legacy_63
    }

    /// Map a legacy 63 province code or name to its post-2025 34-province entity.
    pub fn map_63_to_34(&self, code_or_name: &str) -> Result<&ProvincePost2025, String> {
        let trimmed = code_or_name.trim();
        let p63_idx = self
            .p63_by_code
            .get(trimmed)
            .or_else(|| self.p63_by_key.get(&normalize_search_key(trimmed, true)))
            .copied()
            .ok_or_else(|| format!("Legacy 63 province not found: {code_or_name}"))?;
        let p63 = &self.dataset.provinces_legacy_63[p63_idx];
        let p34_idx = self
            .p34_by_id
            .get(&p63.post_2025_id)
            .copied()
            .ok_or_else(|| format!("Post-2025 province missing for code {}", p63.code))?;
        Ok(&self.dataset.provinces_post_2025[p34_idx])
    }

    /// Map a post-2025 34-province id or name back to its merged legacy 63 provinces.
    pub fn map_34_to_63(&self, id_or_name: &str) -> Result<Vec<&ProvinceLegacy63>, String> {
        let trimmed = id_or_name.trim();
        let p34_idx = self
            .p34_by_id
            .get(trimmed)
            .or_else(|| self.p34_by_key.get(&normalize_search_key(trimmed, true)))
            .copied()
            .ok_or_else(|| format!("Post-2025 province not found: {id_or_name}"))?;
        let p34 = &self.dataset.provinces_post_2025[p34_idx];
        let mut out = Vec::with_capacity(p34.merged_from_63_codes.len());
        for code in &p34.merged_from_63_codes {
            let p63_idx = self
                .p63_by_code
                .get(code)
                .copied()
                .ok_or_else(|| format!("Legacy 63 province missing for code {code}"))?;
            out.push(&self.dataset.provinces_legacy_63[p63_idx]);
        }
        Ok(out)
    }

    /// Resolve a Vietnam location query (special zone, 63-province, 34-province, district, alias, or WGS-84 coordinates).
    pub fn resolve_location(&self, query: &LocationQuery) -> Result<ResolvedLocation, String> {
        match query {
            LocationQuery::Object(obj) => {
                if let Some(code) = &obj.code {
                    if has_control_char(code) {
                        return Err(
                            "LocationQuery field 'code' contains forbidden control characters"
                                .to_string(),
                        );
                    }
                }
                if let Some(name) = &obj.name {
                    if has_control_char(name) {
                        return Err(
                            "LocationQuery field 'name' contains forbidden control characters"
                                .to_string(),
                        );
                    }
                }
                let has_coords = obj.lat.is_some() || obj.lon.is_some();
                let valid_coords = if has_coords {
                    Some(validate_wgs84_coords(obj.lat, obj.lon)?)
                } else {
                    None
                };
                if let Some(non_empty) = obj
                    .code
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .or_else(|| obj.name.as_deref().filter(|s| !s.is_empty()))
                {
                    return self.resolve_location_str(non_empty);
                }
                if let Some((vlat, vlon)) = valid_coords {
                    let (lat_micro_deg, lon_micro_deg, lat, lon) = make_coords(vlat, vlon);
                    let in_vn = (8.0..=23.5).contains(&lat) && (102.0..=117.5).contains(&lon);
                    let lat_s = format_js_f64(lat)?;
                    let lon_s = format_js_f64(lon)?;
                    return Ok(ResolvedLocation {
                        matched_by: LocationMatchedBy::Coordinates,
                        query: format!("{lat_s},{lon_s}"),
                        canonical_name: format!("{lat_s}, {lon_s}"),
                        province_63_code: None,
                        province_63_name: None,
                        post_2025_id: None,
                        post_2025_name: None,
                        district_code: None,
                        district_name: None,
                        lat_micro_deg,
                        lon_micro_deg,
                        lat,
                        lon,
                        tz_zone: if in_vn {
                            Some(if lat >= 17.006 {
                                VietnamTzZone::VnNorthDrv
                            } else {
                                VietnamTzZone::VnSouthRvn
                            })
                        } else {
                            None
                        },
                        koppen_zone: None,
                        wide_longitude_warning: false,
                        lon_span_deg: 0.0,
                    });
                }
                Err("LocationQuery object must provide code, name, or lat/lon".to_string())
            }
            LocationQuery::NameOrCode(raw) => self.resolve_location_str(raw),
        }
    }

    fn resolve_location_str(&self, query: &str) -> Result<ResolvedLocation, String> {
        if has_control_char(query) {
            return Err("Location query contains forbidden control characters".to_string());
        }
        let raw_query = query.trim();
        let comma_idx = raw_query.find(',');
        let has_comma = comma_idx.is_some();
        let primary_raw = match comma_idx {
            Some(idx) => raw_query[..idx].trim(),
            None => raw_query,
        };
        let prov_filter_key = if has_comma {
            let last_comma = raw_query.rfind(',').expect("comma exists");
            Some(normalize_search_key(raw_query[last_comma + 1..].trim(), true))
        } else {
            None
        };
        let key = normalize_search_key(primary_raw, true);
        let full_key = normalize_search_key(raw_query, false);

        // 1. Special zones & islands
        if let Some(&sz_idx) = self
            .sz_by_key
            .get(&raw_query.to_lowercase())
            .or_else(|| self.sz_by_key.get(&key))
            .or_else(|| self.sz_by_key.get(&full_key))
        {
            let sz: &SpecialZone = &self.dataset.special_zones[sz_idx];
            let p63 = self
                .p63_by_code
                .get(&sz.legacy_63_code)
                .map(|&i| &self.dataset.provinces_legacy_63[i]);
            let p34 = self
                .p34_by_id
                .get(&sz.post_2025_id)
                .map(|&i| &self.dataset.provinces_post_2025[i]);
            let (lat_micro_deg, lon_micro_deg, lat, lon) = make_coords(sz.lat, sz.lon);
            return Ok(ResolvedLocation {
                matched_by: LocationMatchedBy::SpecialZone,
                query: raw_query.to_string(),
                canonical_name: sz.name.clone(),
                province_63_code: Some(
                    p63.map(|p| p.code.clone())
                        .unwrap_or_else(|| sz.legacy_63_code.clone()),
                ),
                province_63_name: p63.map(|p| p.short_name.clone()),
                post_2025_id: Some(
                    p34.map(|p| p.id.clone())
                        .unwrap_or_else(|| sz.post_2025_id.clone()),
                ),
                post_2025_name: p34.map(|p| p.short_name.clone()),
                district_code: None,
                district_name: Some(sz.short_name.clone()),
                lat_micro_deg,
                lon_micro_deg,
                lat,
                lon,
                tz_zone: Some(sz.tz_zone),
                koppen_zone: Some(sz.koppen_zone.clone()),
                wide_longitude_warning: false,
                lon_span_deg: 0.0,
            });
        }

        // 2 & 3. Legacy 63 & Post-2025 34 provinces
        if !has_comma {
            if let Some(&p63_idx) = self
                .p63_by_code
                .get(raw_query)
                .or_else(|| self.p63_by_key.get(&key))
            {
                let p63 = &self.dataset.provinces_legacy_63[p63_idx];
                let p34 = self
                    .p34_by_id
                    .get(&p63.post_2025_id)
                    .map(|&i| &self.dataset.provinces_post_2025[i]);
                let (lat_micro_deg, lon_micro_deg, lat, lon) = make_coords(p63.lat, p63.lon);
                let fallback_span =
                    (js_round((p63.max_lon - p63.min_lon) * 10000.0) as f64) / 10000.0;
                return Ok(ResolvedLocation {
                    matched_by: LocationMatchedBy::Legacy63,
                    query: raw_query.to_string(),
                    canonical_name: p63.name.clone(),
                    province_63_code: Some(p63.code.clone()),
                    province_63_name: Some(p63.short_name.clone()),
                    post_2025_id: Some(p63.post_2025_id.clone()),
                    post_2025_name: Some(p63.post_2025_name.clone()),
                    district_code: None,
                    district_name: None,
                    lat_micro_deg,
                    lon_micro_deg,
                    lat,
                    lon,
                    tz_zone: Some(p63.tz_zone),
                    koppen_zone: Some(p63.koppen_zone.clone()),
                    wide_longitude_warning: p34.is_some_and(|p| p.wide_longitude_warning),
                    lon_span_deg: p34.map(|p| p.lon_span_deg).unwrap_or(fallback_span),
                });
            }

            if let Some(&p34_idx) = self
                .p34_by_id
                .get(&raw_query.to_lowercase())
                .or_else(|| self.p34_by_key.get(&key))
            {
                let p34 = &self.dataset.provinces_post_2025[p34_idx];
                let lead_code = p34.merged_from_63_codes[0].clone();
                let lead_name = self
                    .p63_by_code
                    .get(&lead_code)
                    .map(|&i| self.dataset.provinces_legacy_63[i].short_name.clone());
                let (lat_micro_deg, lon_micro_deg, lat, lon) = make_coords(p34.lat, p34.lon);
                return Ok(ResolvedLocation {
                    matched_by: LocationMatchedBy::Post2025,
                    query: raw_query.to_string(),
                    canonical_name: p34.name.clone(),
                    province_63_code: Some(lead_code),
                    province_63_name: lead_name,
                    post_2025_id: Some(p34.id.clone()),
                    post_2025_name: Some(p34.short_name.clone()),
                    district_code: None,
                    district_name: None,
                    lat_micro_deg,
                    lon_micro_deg,
                    lat,
                    lon,
                    tz_zone: Some(p34.tz_zone),
                    koppen_zone: Some(p34.koppen_zone.clone()),
                    wide_longitude_warning: p34.wide_longitude_warning,
                    lon_span_deg: p34.lon_span_deg,
                });
            }
        }

        // 4. Legacy districts (~696)
        let raw_primary_norm_full = normalize_search_key(primary_raw, false);
        let matched_districts: Vec<&IndexedDistrict> =
            if let Some(by_code) = self.dist_by_code.get(raw_query) {
                vec![by_code]
            } else {
                let a = self.dist_by_full_key.get(&raw_primary_norm_full);
                let b = self.dist_by_key.get(&key);
                match (a, b) {
                    (None, None) => Vec::new(),
                    (Some(av), None) => av.iter().collect(),
                    (None, Some(bv)) => bv.iter().collect(),
                    (Some(av), Some(bv)) => {
                        let mut combined: Vec<&IndexedDistrict> =
                            av.iter().chain(bv.iter()).collect();
                        combined.sort_by_key(|item| item.order);
                        combined.dedup_by_key(|item| item.order);
                        combined
                    }
                }
            };

        if !matched_districts.is_empty() {
            let mut chosen = matched_districts[0];
            if let Some(ref pfk) = prov_filter_key {
                if let Some(filtered) = matched_districts.iter().find(|m| {
                    let dist = &self.dataset.districts_legacy[m.dist_idx];
                    m.prov_63_key == *pfk
                        || m.post_2025_key == *pfk
                        || dist.post_2025_id == *pfk
                }) {
                    chosen = filtered;
                }
            } else if matched_districts.len() > 1 {
                if let Some(exact_full) = matched_districts
                    .iter()
                    .find(|m| m.full_key == raw_primary_norm_full)
                {
                    chosen = exact_full;
                }
            }
            let d: &DistrictLegacy = &self.dataset.districts_legacy[chosen.dist_idx];
            let (lat_micro_deg, lon_micro_deg, lat, lon) = make_coords(d.lat, d.lon);
            return Ok(ResolvedLocation {
                matched_by: LocationMatchedBy::District,
                query: raw_query.to_string(),
                canonical_name: format!("{}, {}", d.name, d.province_63_name),
                province_63_code: Some(d.province_63_code.clone()),
                province_63_name: Some(d.province_63_name.clone()),
                post_2025_id: Some(d.post_2025_id.clone()),
                post_2025_name: Some(d.post_2025_name.clone()),
                district_code: Some(d.code.clone()),
                district_name: Some(d.name.clone()),
                lat_micro_deg,
                lon_micro_deg,
                lat,
                lon,
                tz_zone: Some(d.tz_zone),
                koppen_zone: Some(d.koppen_zone.clone()),
                wide_longitude_warning: false,
                lon_span_deg: 0.0,
            });
        }

        // 5. Historical aliases
        if let Some(&alias_idx) = self
            .alias_by_key
            .get(&key)
            .or_else(|| self.alias_by_key.get(&full_key))
        {
            let alias: &HistoricalAlias = &self.dataset.historical_aliases[alias_idx];
            let lead_code = &alias.legacy_63_codes[0];
            let p63_idx = self.p63_by_code[lead_code];
            let p63 = &self.dataset.provinces_legacy_63[p63_idx];
            let p34_idx = self.p34_by_id[&p63.post_2025_id];
            let p34 = &self.dataset.provinces_post_2025[p34_idx];
            let (lat_micro_deg, lon_micro_deg, lat, lon) = make_coords(alias.lat, alias.lon);
            return Ok(ResolvedLocation {
                matched_by: LocationMatchedBy::HistoricalAlias,
                query: raw_query.to_string(),
                canonical_name: alias.name.clone(),
                province_63_code: Some(p63.code.clone()),
                province_63_name: Some(p63.short_name.clone()),
                post_2025_id: Some(p34.id.clone()),
                post_2025_name: Some(p34.short_name.clone()),
                district_code: None,
                district_name: None,
                lat_micro_deg,
                lon_micro_deg,
                lat,
                lon,
                tz_zone: Some(if lat >= 17.006 {
                    VietnamTzZone::VnNorthDrv
                } else {
                    VietnamTzZone::VnSouthRvn
                }),
                koppen_zone: Some(p63.koppen_zone.clone()),
                wide_longitude_warning: p34.wide_longitude_warning,
                lon_span_deg: p34.lon_span_deg,
            });
        }

        Err(format!("Unable to resolve Vietnam location: '{raw_query}'"))
    }
}
