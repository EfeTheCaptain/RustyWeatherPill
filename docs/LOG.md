# CHANGES LOG

## 2026-12-03 — Planner: FEATURE B (Pill toggle) + terminology corrections appended

- SPEC.md: reconciled tooltip mechanism (active(), tooltip_fmt doc-only), updated persistence contract with implemented facts.
- SPEC.md: added §10 FEATURE B — Pill toggle (config, widget lifecycle, WM_TRAY, settings dialog, activation, terminology).
- SPEC.md: added §11 terminology corrections (7 rows, 3 flagged for review).
- SPEC.md: added §12 acceptance criteria (5 items).
- ROADMAP.md: updated gate header; appended M5, M6, M7 with Done when lists and test-count gates (target 35 passing at M7).

## 2026-11-28 — Turkish i18n + pill toggle: manual verification log

Automated gates (orchestrator-verified): `cargo check --all-targets` warning-free; `cargo test` = 35 passed / 0 failed; `cargo build --release` OK.

Worst-case Turkish length (automated report, test `worst_case_header_length_report`):
- Longest TR description "Dolu yağışlı gök gürültülü fırtına" = 34 UTF-16 units.
- Full forecast header "{desc} — Sonraki 12 saat - {city}" = 61 UTF-16 units.
- MANUAL (not auto-verified): open the compiled exe in Turkish mode and confirm the forecast header does not clip at default graph width, and the pill / tray menu / settings labels show no clipping. No window was widened (compact design preserved).

UTF-16 (automated): test `utf16_roundtrip_lossless` proves ç ğ ı İ ö ş ü survive `window::utf16z` + `String::from_utf16` byte-for-byte.

Still MANUAL (human eyeball on the compiled exe, not claimed as verified):
- Visual check of all seven Turkish chars rendering in GDI+ (forecast header, settings labels, tray menu).
- No English visible in Turkish mode across tray menu / tooltip / forecast / loading / error / settings.
- Language persists after restart; switching language does not refetch weather (code-gated on city change).