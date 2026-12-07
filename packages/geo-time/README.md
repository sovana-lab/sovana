# `sovana-geo-time`

Zero-dependency TypeScript/ESM library (`Node.js >= 22` & Browser) for deterministic **NASA JPL `DE440s` lunisolar conversions (`1900–2100`)**, **bi-temporal `63 ↔ 34` Vietnam GIS (`Nghị quyết 202/2025/QH15`)**, **historical North/South Vietnam timezones**, **Meeus True Solar Time**, **WGS-84 Vincenty geodesics**, and **RFC 8785 Canonical JSON SHA-256** verification.

- **Source Repository:** [https://github.com/sovana-lab/sovana](https://github.com/sovana-lab/sovana)
- **Live Reference App:** [https://vanmenh-tuvi.vercel.app](https://vanmenh-tuvi.vercel.app)
- **MCP Server:** `npx -y sovana-mcp@0.3.0`

---

## Install

```bash
npm install sovana-geo-time
# or
pnpm add sovana-geo-time
```

*(Note: Python `sovana` on PyPI is currently pending (`HTTP 404`); use TypeScript `sovana-geo-time` or build Python `sovana` from `https://github.com/sovana-lab/sovana`.)*

---

## Key Capabilities

- **NASA JPL `DE440s` Binary Ephemeris (`58,904` bytes / `58.9 KB`):** Verified across `73,414` civil days (`1900-01-01..2100-12-31`, `146,828` VN+CN checks) with `0` SHA-256 drift against Python.
- **Decision `121-CP` Divergence Detection:** Automatically compares Vietnam `UTC+7` (`105°E`) vs Beijing `UTC+8` (`120°E`), catching `2,874` divergent civil days, `10` Tết divergences (`1968`, `1985`, `2007`, `2030`, `2053`, etc.), and `6` leap-month divergences.
- **Bi-Temporal Vietnam GIS:** Resolves `34` post-2025 provinces, `63` legacy provinces, `696` legacy districts, `26` historical aliases (`Sài Gòn`, `Gia Định`, `Hà Tây`), and `24` special zones/islands.
- **Historical Timezone Resolver (`17.006°N`):** Separates `VN_NORTH_DRV` vs `VN_SOUTH_RVN` (`1960–1975` South `UTC+8` vs North `UTC+7`, `1947–1955` contested zones, `1945` `UTC+9`, pre-1911 LMT).
- **Trạch Nhật Electional Engine (`evaluateElectionalDay`, `findAuspiciousDates`):** Computes 12 Trực (*Kiến–Trừ*), 28 Lunar Mansions (*Nhị Thập Bát Tú*), 12 Hoàng/Hắc Đạo days & 6 Hoàng Đạo hours, classical lunar/branch taboos, and personalized Thái Tuế / Nhật Trụ / Dụng Thần scoring with RFC 8785 SHA-256 digests.
- **Bundle Footprint:** `22,135 B` gzipped ESM (`0` third-party runtime dependencies).

---

## Usage (Node.js)

```ts
import {
  normalizeBirthTemporal,
  resolveLocation,
  sha256Canonical,
} from 'sovana-geo-time';

const loc = resolveLocation('Sài Gòn');
console.log(loc.canonicalName, loc.post2025Id, loc.tzZone);
// -> Sài Gòn, tp-ho-chi-minh, VN_SOUTH_RVN

const temporal = normalizeBirthTemporal({
  year: 1968,
  month: 5,
  day: 15,
  hour: 1,
  minute: 15,
  location: 'Sài Gòn',
  calendarMode: 'VN_HISTORICAL',
});

console.log(
  temporal.timezone.utcOffsetLabel,      // "+08:00"
  temporal.trueSolarTime.formattedTime,  // "00:25:31"
  temporal.trueSolarTime.shichenBranchVi,// "Tý"
  sha256Canonical(temporal),
);
```

### Browser Initialization

For browser bundles, import from `sovana-geo-time/data` (`initGeoTimeBrowser`, `preloadGeoTimeData`) to load the binary ephemeris and JSON datasets over static URLs before calling synchronous temporal functions.

---

## License

AGPL-3.0-only (Commercial Dual-License & Trademark Policy apply) — [https://github.com/sovana-lab/sovana/blob/main/LICENSE](https://github.com/sovana-lab/sovana/blob/main/LICENSE)
