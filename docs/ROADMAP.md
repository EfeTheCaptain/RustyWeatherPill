# ROADMAP — Week columns, 24-hour graph, graph text size, Settings layout fix

Design and seams: `docs/SPEC.md` (line refs there are HEAD `c9eac1c`).
Baseline (verified 2026-12-30): `cargo check --all-targets` 0 warnings; `cargo test`
**47 passed / 0 failed**. Gates per milestone: `cargo check --all-targets` (0 warnings),
`cargo test` (0 failed). Final target: **52 passed / 0 failed**.

## Dispatch order and file ownership

| Task | Wave | Files owned | Depends on |
|---|---|---|---|
| T1 | 1 | `src\lang.rs` (add `lbl_graph_text_size`; set 24-hour VALUES on `btn_12h`/`next_12_hours`; extend the two non-empty tests) | — |
| T2 | 1 | `src\config.rs` (`GRAPH_TEXT_SCALES`, `graph_text_scale` field, Default 1.35, sanitize snap, +1 test) | — |
| T3 | 1 | `src\weather.rs` (`HOURLY_COUNT` 12→24, doc, +1 test) | — |
| T4 | 2 | `src\ui\forecast.rs`, `src\ui\gdip.rs`, `src\app.rs`, `src\lang.rs` (rename `btn_12h`→`btn_24h`, `next_12_hours`→`next_24_hours` ONLY) | T1 (new field exists) |
| T5 | 2 | `src\ui\settings.rs` | T1 (`lbl_graph_text_size`), T2 (`graph_text_scale`, `GRAPH_TEXT_SCALES`) |

Rules:
- Wave 1 = three parallel coders, strictly disjoint files. Wave 2 = two parallel coders,
  strictly disjoint files (T4's lang.rs edit is rename-only; T5 never touches those fields).
- `src\ui\forecast.rs` has a single owner: T4 (which also owns its two coupled seams,
  gdip.rs and the app.rs call site — the `Forecast::new` signature change must never be
  dispatched without its call site, and the lang rename must never land without the
  forecast.rs uses; both are inside T4 for that reason).
- Gate only at wave boundaries: after wave 1 the tree compiles and passes; wave 2's T4/T5
  land in one tree state, gate after both.
- `Cargo.toml`, `src\ui\widget.rs`, `src\ui\theme.rs`, `src\net.rs` are untouched.

## MS1 — Data + strings + config (wave 1: T1 + T2 + T3, parallel)

Goal: the app fetches 24 hours, knows the 24-hour labels, and carries the new setting —
with rendering still on the old 12-point look.

Work:
- T3 `weather.rs`: `HOURLY_COUNT: usize = 24` (L13); doc L272 → "Next 24 city-local hours";
  test `hourly_count_is_24` (`assert_eq!(HOURLY_COUNT, 24)`).
- T1 `lang.rs`: field `lbl_graph_text_size` (EN "Graph text size", TR "Grafik metni
  boyutu") in `Texts`, EN and TR tables; set `btn_12h` = "24 hours"/"24 saat" and
  `next_12_hours` = "Next 24 hours"/"Sonraki 24 saat" (field NAMES unchanged — T4 renames);
  extend `tr_fields_are_non_empty` and `new_fields_non_empty_in_both_en_and_tr` with the
  new field.
- T2 `config.rs`: `pub const GRAPH_TEXT_SCALES: [f32; 3] = [1.0, 1.35, 1.75];`, field
  `graph_text_scale: f32` (Default 1.35), `sanitize()` snap-to-nearest; test
  `graph_text_scale_default_and_sanitize` (missing → 1.35; 9.9 → 1.75; 0.5 → 1.0;
  round-trip).

Done when:
- `cargo check --all-targets` 0 warnings; `cargo test` **49 passed / 0 failed**
  (47 + config 1 + weather 1).
- `cargo test graph_text_scale` passes with a legacy settings.json body embedded in the
  test (no key → 1.35).
- `grep -n "HOURLY_COUNT" src\weather.rs` shows 24 and its doc says 24 hours.
- `Cargo.toml` byte-identical to baseline.

## MS2 — Rendering + Settings UI (wave 2: T4 + T5, parallel, gated together)

Goal: week view is 7 bordered column islands; the graph shows 24 hours with thinned
labels and scaled text; Settings has the size row, no overlap, aligned controls.

Work:
- T4 `forecast.rs` (+`gdip.rs`, `app.rs`, lang rename) per SPEC §2-§4.3:
  - `hour_label_step` thinning on hour labels AND precip % texts; bars/points untouched.
  - `pad_left = 34.0 * text_scale`; annotation offset `py - 16.0 * text_scale`;
    `DAILY_BTN_W` 64→72.
  - `draw_week` rewrite to columns: `week_island_x_w`, `week_show_desc`,
    `week_block_start`, AXIS/GRID rounded stroke (radius 6/5), centered ellipsis slots
    (day `font_label`, desc `font_label` gated by width, temps `font_status`, precip
    `precip_color`), `line_h = 18.0 * text_scale`, desc threshold 56px; delete
    `week_row_h` + its test; w ≤ 0 guard.
  - `gdip.rs`: `StringFormat::new_center_no_wrap_ellipsis()`.
  - `Forecast::new` gains `text_scale: f32` after `bold`; all four font pts multiplied;
    `app.rs` call site passes `self.cfg.graph_text_scale` (atomic with the signature).
  - `lang.rs`: rename `btn_12h`→`btn_24h`, `next_12_hours`→`next_24_hours` (struct, EN,
    TR, the two non-empty tests' references) — same task as the forecast.rs uses.
  - Header uses `next_24_hours`; 12-hour doc comments → 24-hour.
  - Tests: +`hour_label_step_thresholds`, +`week_island_geometry`,
    +`week_columns_desc_threshold_and_centering`, +`graph_label_width_report` (print +
    soft assert ≤ 56px; keep the print if the assert is flaky and note it in LOG.md).
- T5 `settings.rs` per SPEC §1, §4.2, §5:
  - FIX: `y += ROW_H;` between the ID_SHOW_PILL `btn_at` (L371) and ID_GRAPH_BOLD
    `btn_at` (L379).
  - New row after Graph scale: `ID_GRAPH_TEXT = 1017` combo (localized small/medium/
    large, `nearest_text_scale` load, save wiring, relabel rebuild + label-array insert
    between `lbl_graph_scale` and `lbl_ui_size`).
  - Alignment: `const CTRL_RIGHT: i32 = 16 + (CLIENT_W - 32) - 40;` (529); right-align
    the ui-size trio (`CTRL_RIGHT - 284`), pill and bold toggles
    (`CTRL_RIGHT - <measured>`); `resize_self_labelled` pins the RIGHT edge; clamp
    `CTRL_RIGHT - 220`; remove `CTRL_X` if unused. `CLIENT_H` stays 922 (buttons end
    854..890).

Done when:
- `cargo check --all-targets` 0 warnings; `cargo test` **52 passed / 0 failed**
  (49 − 1 deleted week-row test + 4 forecast tests); `cargo build --release` succeeds.
- `grep -rn "week_row_h\|btn_12h\|next_12_hours\|CTRL_X" src` is empty.
- Manual EN, default settings (fresh %LOCALAPPDATA% settings.json is fine):
  - Settings: "Graph text bold" sits BELOW "Show pill in taskbar" (no overlap, ~18px
    gap); new "Graph text size" row between Graph scale and Interface size, defaulting
    to "Medium"; every control's right edge lines up; labels line up on the left;
    Save → relabel order intact after switching Language to Turkish and back.
  - Graph: header "Next 24 hours"; 24 points; hour labels and precip % never collide at
    480 and at 960 wide; bars still visible.
  - Text size: Small ≈ the old look; Medium (default) clearly bigger with Y labels clear
    of the plot; Large larger with no glyph clipping beyond the accepted ≤3px box clip.
  - Week: 7 bordered islands; day/desc/min-max/precip in each; desc hidden at 320 px
    width; longest TR description ("Dolu yağışlı gök gürültülü fırtına") stays one line
    (ellipsis) at 480; switch button works both directions; resize while open reflows.
- Manual TR: "24 saat" / "Sonraki 24 saat" / "Grafik metni boyutu" all shown; no English
  leaks in the popup or Settings in TR mode.

## MS3 — Release and record (no code)

Work: orchestrator records the round in `docs\LOG.md` (including the
`graph_label_width_report` printed measurements and the manual MS2 checklist results);
`docs\CHANGES.md` already carries the verbatim request. `cargo build --release`, run the
MS2 manual checklist on the release exe, commit.

Done when:
- Release exe starts, pill renders, popup opens; 24-hour graph, week columns, size combo,
  fixed Settings layout all verified on the release binary.
- `cargo test` still 52/0 on the release tree; working tree committed with the round's
  log entries.
