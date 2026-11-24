import { loadGeoDataset } from './data.js';
import type {
  DistrictLegacy,
  LocationQuery,
  ProvinceLegacy63,
  ProvincePost2025,
  ResolvedLocation,
} from './types.js';

export function stripAccents(text: string): string {
  return text
    .replace(/đ/g, 'd')
    .replace(/Đ/g, 'D')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .normalize('NFC');
}

export function normalizeSearchKey(text: string, stripAdminPrefix = true): string {
  let s = stripAccents(text).toLowerCase().trim();
  s = s.replace(/[-_/,.()]+/g, ' ').replace(/\s+/g, ' ').trim();
  if (stripAdminPrefix) {
    for (const pfx of ['thanh pho ', 'thi xa ', 'tinh ', 'quan ', 'huyen ', 'tp ', 'tx ']) {
      if (s.startsWith(pfx)) {
        s = s.slice(pfx.length).trim();
        break;
      }
    }
  }
  s = s.replace(/\bqui\b/g, 'quy').replace(/\s+/g, ' ').trim();
  return s;
}

function makeCoords(lat: number, lon: number): { latMicroDeg: number; lonMicroDeg: number; lat: number; lon: number } {
  const latMicroDeg = Math.round(lat * 1_000_000);
  const lonMicroDeg = Math.round(lon * 1_000_000);
  return {
    latMicroDeg,
    lonMicroDeg,
    lat: latMicroDeg / 1_000_000,
    lon: lonMicroDeg / 1_000_000,
  };
}

export function listProvinces34(): readonly ProvincePost2025[] {
  return loadGeoDataset().provincesPost2025;
}

export function listProvinces63(): readonly ProvinceLegacy63[] {
  return loadGeoDataset().provincesLegacy63;
}

export function map63To34(codeOrName: string): ProvincePost2025 {
  const geo = loadGeoDataset();
  const key = normalizeSearchKey(codeOrName);
  const p63 = geo.provincesLegacy63.find(
    (p) => p.code === codeOrName.trim() || normalizeSearchKey(p.shortName) === key || normalizeSearchKey(p.name) === key,
  );
  if (!p63) {
    throw new Error(`Legacy 63 province not found: ${codeOrName}`);
  }
  const p34 = geo.provincesPost2025.find((p) => p.id === p63.post2025Id);
  if (!p34) {
    throw new Error(`Post-2025 province missing for code ${p63.code}`);
  }
  return p34;
}

export function map34To63(idOrName: string): ProvinceLegacy63[] {
  const geo = loadGeoDataset();
  const key = normalizeSearchKey(idOrName);
  const p34 = geo.provincesPost2025.find(
    (p) => p.id === idOrName.trim() || normalizeSearchKey(p.shortName) === key || normalizeSearchKey(p.name) === key,
  );
  if (!p34) {
    throw new Error(`Post-2025 province not found: ${idOrName}`);
  }
  const codeSet = new Set(p34.mergedFrom63Codes);
  return geo.provincesLegacy63.filter((p) => codeSet.has(p.code));
}

export function resolveLocation(query: LocationQuery): ResolvedLocation {
  const geo = loadGeoDataset();
  const p34ById = new Map(geo.provincesPost2025.map((p) => [p.id, p]));
  const p63ByCode = new Map(geo.provincesLegacy63.map((p) => [p.code, p]));

  if (typeof query !== 'string') {
    if (query.code || query.name) {
      const text = query.code ?? query.name ?? '';
      return resolveLocation(text);
    }
    if (query.lat !== undefined && query.lon !== undefined) {
      const c = makeCoords(query.lat, query.lon);
      const inVn = c.lat >= 8.0 && c.lat <= 23.5 && c.lon >= 102.0 && c.lon <= 117.5;
      return {
        matchedBy: 'coordinates',
        query: `${c.lat},${c.lon}`,
        canonicalName: `${c.lat}, ${c.lon}`,
        province63Code: null,
        province63Name: null,
        post2025Id: null,
        post2025Name: null,
        districtCode: null,
        districtName: null,
        ...c,
        tzZone: inVn ? (c.lat >= 17.006 ? 'VN_NORTH_DRV' : 'VN_SOUTH_RVN') : null,
        koppenZone: null,
        wideLongitudeWarning: false,
        lonSpanDeg: 0,
      };
    }
    throw new Error('LocationQuery object must provide code, name, or lat/lon');
  }

  const rawQuery = query.trim();
  const parts = rawQuery.split(',').map((s) => s.trim()).filter(Boolean);
  const primaryRaw = parts[0] ?? rawQuery;
  const provFilterKey = parts.length > 1 ? normalizeSearchKey(parts[parts.length - 1]!) : null;
  const key = normalizeSearchKey(primaryRaw);
  const fullKey = normalizeSearchKey(rawQuery, false);

  // 1. Special zones & islands
  for (const sz of geo.specialZones) {
    if (
      sz.id === rawQuery.toLowerCase() ||
      normalizeSearchKey(sz.shortName) === key ||
      normalizeSearchKey(sz.name) === key ||
      normalizeSearchKey(sz.name, false) === fullKey
    ) {
      const p63 = p63ByCode.get(sz.legacy63Code);
      const p34 = p34ById.get(sz.post2025Id);
      const c = makeCoords(sz.lat, sz.lon);
      return {
        matchedBy: 'special_zone',
        query: rawQuery,
        canonicalName: sz.name,
        province63Code: p63?.code ?? sz.legacy63Code,
        province63Name: p63?.shortName ?? null,
        post2025Id: p34?.id ?? sz.post2025Id,
        post2025Name: p34?.shortName ?? null,
        districtCode: null,
        districtName: sz.shortName,
        ...c,
        tzZone: sz.tzZone,
        koppenZone: sz.koppenZone,
        wideLongitudeWarning: false,
        lonSpanDeg: 0,
      };
    }
  }

  // 2. Legacy 63 provinces (unless user passed "District, Province")
  if (parts.length === 1) {
    for (const p63 of geo.provincesLegacy63) {
      if (
        p63.code === rawQuery ||
        normalizeSearchKey(p63.shortName) === key ||
        normalizeSearchKey(p63.name) === key
      ) {
        const p34 = p34ById.get(p63.post2025Id);
        const c = makeCoords(p63.lat, p63.lon);
        return {
          matchedBy: 'legacy63',
          query: rawQuery,
          canonicalName: p63.name,
          province63Code: p63.code,
          province63Name: p63.shortName,
          post2025Id: p63.post2025Id,
          post2025Name: p63.post2025Name,
          districtCode: null,
          districtName: null,
          ...c,
          tzZone: p63.tzZone,
          koppenZone: p63.koppenZone,
          wideLongitudeWarning: p34?.wideLongitudeWarning ?? false,
          lonSpanDeg: p34?.lonSpanDeg ?? Math.round((p63.maxLon - p63.minLon) * 10000) / 10000,
        };
      }
    }

    // 3. Post-2025 34 provinces (by slug id or name)
    for (const p34 of geo.provincesPost2025) {
      if (
        p34.id === rawQuery.toLowerCase() ||
        normalizeSearchKey(p34.shortName) === key ||
        normalizeSearchKey(p34.name) === key
      ) {
        const leadCode = p34.mergedFrom63Codes[0]!;
        const c = makeCoords(p34.lat, p34.lon);
        return {
          matchedBy: 'post2025',
          query: rawQuery,
          canonicalName: p34.name,
          province63Code: leadCode,
          province63Name: p63ByCode.get(leadCode)?.shortName ?? null,
          post2025Id: p34.id,
          post2025Name: p34.shortName,
          districtCode: null,
          districtName: null,
          ...c,
          tzZone: p34.tzZone,
          koppenZone: p34.koppenZone,
          wideLongitudeWarning: p34.wideLongitudeWarning,
          lonSpanDeg: p34.lonSpanDeg,
        };
      }
    }
  }

  // 4. Legacy districts (~696)
  const rawPrimaryNormFull = normalizeSearchKey(primaryRaw, false);
  const matchedDistricts: DistrictLegacy[] = [];
  for (const d of geo.districtsLegacy) {
    if (
      d.code === rawQuery ||
      normalizeSearchKey(d.name, false) === rawPrimaryNormFull ||
      normalizeSearchKey(d.name, true) === key
    ) {
      matchedDistricts.push(d);
    }
  }
  if (matchedDistricts.length > 0) {
    let chosen = matchedDistricts[0]!;
    if (provFilterKey) {
      const filtered = matchedDistricts.find(
        (d) =>
          normalizeSearchKey(d.province63Name) === provFilterKey ||
          normalizeSearchKey(d.post2025Name) === provFilterKey ||
          d.post2025Id === provFilterKey,
      );
      if (filtered) chosen = filtered;
    } else if (matchedDistricts.length > 1) {
      // Deterministic tie-breaker: prefer exact prefix match (e.g. Quận vs Huyện), then lowest GSO code
      const exactFull = matchedDistricts.find((d) => normalizeSearchKey(d.name, false) === rawPrimaryNormFull);
      chosen = exactFull ?? matchedDistricts[0]!;
    }
    const c = makeCoords(chosen.lat, chosen.lon);
    return {
      matchedBy: 'district',
      query: rawQuery,
      canonicalName: `${chosen.name}, ${chosen.province63Name}`,
      province63Code: chosen.province63Code,
      province63Name: chosen.province63Name,
      post2025Id: chosen.post2025Id,
      post2025Name: chosen.post2025Name,
      districtCode: chosen.code,
      districtName: chosen.name,
      ...c,
      tzZone: chosen.tzZone,
      koppenZone: chosen.koppenZone,
      wideLongitudeWarning: false,
      lonSpanDeg: 0,
    };
  }

  // 5. Historical aliases (Sài Gòn, Gia Định, Hà Tây, Sông Bé...)
  for (const alias of geo.historicalAliases) {
    const names = [alias.name, ...alias.aliases];
    if (names.some((n) => normalizeSearchKey(n) === key || normalizeSearchKey(n, false) === fullKey)) {
      const leadCode = alias.legacy63Codes[0]!;
      const p63 = p63ByCode.get(leadCode)!;
      const p34 = p34ById.get(p63.post2025Id)!;
      const c = makeCoords(alias.lat, alias.lon);
      return {
        matchedBy: 'historical_alias',
        query: rawQuery,
        canonicalName: alias.name,
        province63Code: p63.code,
        province63Name: p63.shortName,
        post2025Id: p34.id,
        post2025Name: p34.shortName,
        districtCode: null,
        districtName: null,
        ...c,
        tzZone: c.lat >= 17.006 ? 'VN_NORTH_DRV' : 'VN_SOUTH_RVN',
        koppenZone: p63.koppenZone,
        wideLongitudeWarning: p34.wideLongitudeWarning,
        lonSpanDeg: p34.lonSpanDeg,
      };
    }
  }

  throw new Error(`Unable to resolve Vietnam location: '${rawQuery}'`);
}
