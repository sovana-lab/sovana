---
description: Run the 3-Stage Master Tử Vi Consultation (Context & Nghiệm Lý sweep -> Pure School Causality -> Action Plan & Memory Calibration) via sovana-mcp
---

# `/tu-vi` — 3-Stage Master Tử Vi Đẩu Số Consultation

Follow the `thay-tu-vi` skill strictly.

1. **Stage 1 — Context & Nghiệm Lý First**:
   - Collect birth date (Solar or Lunar), clock time (`hour`, `minute`), `gender` (`male` | `female`), birthplace (`location`), optional `targetYear`, and `silo` (`nam-phai`, `toan-thu`, `bac-phai-phi-tinh`, `both`, or `all`).
   - Ask 2–3 brief real-life questions (career/work model, family stage, priority decision) and explicitly treat the chart as a structural tendency & timing map (acknowledging twin-chart divergence by environment and choices).
   - If the birth hour is missing or near a shichen/historical timezone boundary, invoke `/dinh-gio` (`rectify_birth_hour`) first.
   - Invoke `convert_vietnam_calendar` (if Lunar), `resolve_vietnam_location`, `compile_ziwei_chart` (`calendarMode: "VN_HISTORICAL"`), and **`sweep_past_years`** (recent 4–5 years) to verify 2–3 past milestones before forecasting forward.
2. **Stage 2 — Pure School Causality (Zero "Lẩu Phái")**:
   - Keep `nam-phai`, `toan-thu`, and `bac-phai-phi-tinh` strictly isolated; flag `temporal.uncertainty` and `empiricalForks`.
   - For `nam-phai`/`toan-thu`, trace *Tam Phương Tứ Chính*, *Đối Cung*, *Cách Cục*, and *Đại Hạn/Lưu Niên*.
   - For `bac-phai-phi-tinh`, trace *Lai Nhân Cung (Thể/Dụng)*, *Phi Lộc–Phi Kỵ*, *Tự Hóa Ly Tâm/Hướng Tâm*, *Nhập Khố*, and *Lưu Nguyệt*.
3. **Stage 3 — Action Plan & Memory Calibration**:
   - Deliver 3 concrete, context-grounded decisions citing `chartSha256` & `sweepSha256`, and offer opt-in persistence via `manage_dossier` or connected Memory MCPs (`/nghiem-ly`).
