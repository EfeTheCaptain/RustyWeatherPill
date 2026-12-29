# CHANGES LOG

## 2026-12-14 — Planner: SETTINGS — Save-stay-open + Live relabel + Show-pill widen (revised per user decisions + coder-brief gap fixes)

- SPEC.md §14 rewritten: Save-stay-open + **immediate live relabel on Save** (in-place SetWindowText per child, preserves edits/selections/focus) + **show-pill button measured-width widen** (GetTextExtentPoint32 + 24px padding, clamped, height 32, no CLIENT_H growth). Removed: wrap/DT_WORDBREAK, CLIENT_H+50, draw_button wrap param, rebuild_controls destroy+recreate.
- ROADMAP.md M11 updated: relabel_controls in-place, measure_text_at_dpi new helper, live relabel acceptance checks added.
- Decisions locked (user): "Apply right away", "Rename immediately", "Widen button instead", "Leave others alone", "Yes, bit taller" (approved in wrap context, now N/A), "Yes, Esc cancels", "Skip second apply", "Allow extra fixes" (none identified concretely tied).
- Assumptions updated (10 items, 8 [decided], 2 [assumed]): live-apply semantics, in-place relabel, measured-width widen, CLIENT_H unchanged, Esc handler, Ok-arm removal safe, freeze other controls, static language combo items, section/tip repaint via InvalidateRect, owner-draw buttons pick up new text.
- Pill (FEATURE C) remains done/accepted per 2026-12-14 log.

## 2026-12-14 — Planner: SETTINGS — coder-brief gap fixes (amendment to §14/M11)

- **Gap 1 (labels no IDs)**: `Dialog` gains `label_hwnds: [HWND; 9]`; `lbl()` stores each HWND; `relabel_controls` iterates array — no GetDlgItem needed.
- **Gap 2 (no combo_clear)**: `controls.rs` adds `combo_clear(hwnd)` using `SendMessageW(hwnd, CB_RESETCONTENT, 0, 0)`; `relabel_controls` uses it for language combo.
- **Gap 3 (apply() missing pill/city effects)**: `SettingsHost` trait adds `apply_live(&mut self, old_cfg: &Settings)`; `App` implements with `lang::set`, `apply_config`, `if show_pill changed build_widget`, `if city changed fetch_weather`; `save()` captures `old_cfg` before commit, calls `host.apply_live(&old_cfg)`; `run_settings()` Ok-arm removed entirely.
- Files/functions table updated with exact changes.

## 2026-12-14 — Planner: SETTINGS — Save-stay-open + Show-pill wrap (two issues)

- SPEC.md: added §14 (Save-stay-open live-apply mechanism, show-pill DT_WORDBREAK wrap, Esc→Cancel, CLIENT_H+50, draw_button wrap param, run_settings Ok-arm removal).
- ROADMAP.md: appended M11 milestone with Done-when gates (cargo check/test/build + 9 manual checks).
- Assumptions listed (8 items) require user approval before coder dispatch.
- Pill (FEATURE C) remains done/accepted per 2026-12-14 log.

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

## 2026-12-14 — Planner: FEATURE C (Always-invisible capsule background) — bugfix round 4

- **Round-3 root cause corrected**: researcher verified `gdipluspixelformats.h` —
  `PixelFormat32bppPARGB` = `0x000E_200B` (index 11 + PAlpha). Code used `0x000E_200A`
  (index 10 + PAlpha = malformed ARGB) → GDI+ drawing silently no-ops → zero bits
  committed → uniform taskbar color (round-3) AND initial invisibility (round-1 same bad
  constant). **Single core fix**: `gdip.rs:375` `fmt = 0x000E_200B`.
- **Everything else stands** (orchestrator confirmed lines):
  - `stride = w * 4` explicit (keep)
  - No premultiply loop (keep removed)
  - `GdipFlush(g)` wrapper `gdip.rs:103-107` + call `widget.rs:591` (keep)
  - Present-after-MoveWindow `position_core` + `drag_to` + construction timing (keep)
  - ULW error log dir already `%LOCALAPPDATA%\WeatherPill\debug.log` (matches
    `config.rs:116` — refuted researcher claim of mismatch)
  - Tray H4 explicitly OUT (user: restore-only)
- **Fallback trigger** (contingency only, not primary): if release screen-capture still
  shows no text → fallback ARGB `0x0026_200A` + single premultiply (round-2 approach).
- Acceptance: orchestrator screen BitBlt — rest text-color cluster present over taskbar;
  hover mean luminance UP (translucent white `0x4FFFFFFF`, not black); drag persists;
  pill click opens forecast.
- **All assumptions re-approved** — SPEC locked for coder.
## 2026-12-29 STOP CHECKPOINT (user-ordered)
Committed b03b1fa: foundation (config graph_text_bold, lang 11 EN/TR strings, weather get_daily/daily_from_json + tests, settings bold toggle, SPEC/ROADMAP). Verified: cargo check 0 warnings, cargo test 40 passed.
Stash 'T5 partial' holds src/ui/forecast.rs WIP (precip threshold colors, bold param on Forecast::new, 7-day button + WM_DAILY_OPEN) - does NOT compile alone; app.rs call site unwired.
REMAINING: (1) git stash pop, finish/verify forecast.rs; (2) new src/ui/daily.rs 7-day popup + ui/mod.rs; (3) app.rs wiring (bold pass-through, WM_DAILY_OPEN/RESULT/CLOSED arms, daily cleared at 4 graph-close sites); (4) cargo test 41+ target, cargo build --release, manual smoke.
HALTED worker report (stashed forecast.rs): all edits applied, file syntactically complete, NOT compiled (app.rs arity error expected; wiring task must pass bold as 8th arg). Button: 64x20 top-right at (cw-72,4), IDC_HAND cursor, WM_DAILY_OPEN on press+release inside; press-on-button/release-outside closes graph. precip_color consts 0xFF_5A_A0_FF/0xFF_FF_C1_07/0xFF_FF_8C_00/0xFF_F4_43_36.
