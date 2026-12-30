# SPEC — Week columns, 24-hour graph, graph text size, Settings layout fix

History (one line per round): b813446 separate 7-day popup → 42da03c/c9eac1c 7-day view
inside the graph popup with rows → this round: 7 bordered day columns, 12h→24h graph,
graph-text-size setting, Settings overlap/alignment fix.

Baseline (verified 2026-12-30 at HEAD `c9eac1c`, tree clean except `docs/CHANGES.md`):
`cargo check --all-targets` → **0 warnings**; `cargo test` → **47 passed / 0 failed**.

Source of truth: `docs/CHANGES.md` 2026-12-30 entry (user, verbatim): "Good. You stacked
days rows. Columns would look nicer, Turn columns Each day should it's own island (drawn
border stroke). Also let's increase 12h range 24hr. Bold font option in settings overlapped
by 'show pill in taskbar'. Text in graph view too small. Add options adjust and option
aligned properly."

## 0. ASSUMPTIONS (reject in one pass)

1. `[decided]` Week view = 7 vertical COLUMNS (islands), one per day, replacing the 7 rows.
2. `[decided]` Island = filled panel + 1px drawn border stroke, using the popup's own fixed
   dark palette (GRID fill, AXIS border) — NOT `theme::` (the popup is intentionally
   un-themed, forecast.rs:99). Same stroke pattern as the switch button (outer AXIS rounded
   fill + inner GRID rounded fill inset 1px, forecast.rs:298-300).
3. `[decided]` Hourly range 12 → 24 city-local hours.
4. `[decided]` New persisted setting `graph_text_scale` scaling the popup's four GDI+ fonts.
5. `[assumed]` Graph text size control = a 3-item combo (Small/Medium/Large), values
   `1.0 / 1.35 / 1.75`, **default Medium (1.35)** — the default is bigger than today so the
   "too small" complaint is fixed for existing users with no settings change. Reuses the
   GRAPH_SCALES combo pattern and the existing `small/medium/large` lang fields.
6. `[assumed]` The scale multiplies all four popup fonts (header 8.5, label 7.5, status 9.0,
   precip 7.0 pt). Week view inherits it (it uses font_header/font_label/font_status).
   It does NOT touch the taskbar pill (pill keeps font_size/font_scale_pct).
7. `[assumed]` Setting changes apply to the NEXT popup open (same semantics as the existing
   bold toggle; no live re-font of an open popup).
8. `[assumed]` Hour-label thinning: draw the hour label and the precip % text only every
   `step`-th point, `step = max(1, ceil(56.0 / spacing))` — i.e. every 3rd at the default
   480px/24-point window. Bars and curve points stay at all 24.
9. `[assumed]` Settings alignment rule: labels stay left at `inner_left`; EVERY control's
   right edge sits at the card's inner right edge (`CTRL_RIGHT = 529`). Today 6 rows already
   do this; the ui-size button trio and the two self-labelled toggles move to it.
10. `[assumed]` `CLIENT_H` stays 922: the missing `y += ROW_H` fix (+50) and the new size
    row (+50) are exactly absorbed by the slack added last round (872→922).
11. `[assumed]` No other feature changes: no per-day click, no hover, no live re-font,
    no pill changes, no new crates (`Cargo.toml` untouched).

## 1. THE SETTINGS OVERLAP BUG — exact diagnosis (verified, not guessed)

`src\ui\settings.rs` `build()`:
- L363 `y += ROW_H;` advances past the Language row → pill row sits at y=684 (L371
  `btn_at(ID_SHOW_PILL, …, CTRL_X, y, pill_w, 32)`).
- **No `y += ROW_H;` exists between L371 and L379.** L379
  `btn_at(ID_GRAPH_BOLD, …, CTRL_X, y, bold_w, 32)` places the bold toggle at the SAME
  y=684 → pixel-perfect overlap. The L372 comment ("placed after the pill row") states the
  intent; the advance is missing.
- Consequence today: card2 bottom is computed from the un-advanced y (736 instead of 786),
  and the tip row + Save/Cancel sit 50px higher than the 922 CLIENT_H was raised for.

**Fix (T5, one line + one new row):** insert `y += ROW_H;` between the two `btn_at` calls
(after L371). `card_bottom = y + 32 + bottom_pad` then naturally extends the card to 786,
tip_rect moves to 808, Save/Cancel to 854..890 — inside CLIENT_H 922 with a 32px bottom
margin. No CLIENT_H change.

## 2. WEEK VIEW — 7 column islands (`draw_week` rewrite, forecast.rs:433-474)

Kept unchanged: header `daily_title — city` (narrowed for the button), separator at y=28,
`WEEK_TOP = 32`, switch button, close-on-click, `effective_view`, `row_label`/`weekday_label`
helpers and their tests.

New pure functions (all unit-tested):
```rust
fn week_island_x_w(cw: i32, i: usize) -> (f32, f32)
// w = (cw - 2*8 - 6*6) / 7   (8px outer margins, 6px gaps)
// x = 8 + i * (w + 6)
fn week_show_desc(island_w: f32) -> bool          // island_w >= 56.0
fn week_block_start(island_h: f32, line_h: f32, slots: usize) -> f32
// ((island_h - slots as f32 * line_h) / 2.0).max(2.0)   (vertical centering, clamp)
```
- Deleted: `week_row_h` + its test (rows are gone).
- Island band: y0 = `WEEK_TOP` (32), height = `ch - 6 - 32` (bottom margin 6). Islands are
  drawn only for `self.days` entries (i in 0..days.len(), ≤ 7); trailing space stays empty.
- Island card: `fill_rounded(AXIS, (x, y0, w, h), 6.0)` then `fill_rounded(GRID,
  (x+1, y0+1, w-2, h-2), 5.0)` — the switch-button stroke pattern, radius 6.
- Guard: if `w <= 0.0` (degenerate client rect) skip the island content entirely.
- Content block, horizontally centered, inset 4px each side; `line_h = 18.0 * text_scale`;
  `slots = 4` when the description shows else `3`; `ys = y0 + week_block_start(h, line_h, slots)`:
  1. day label — `row_label` (row 0 = today), `font_label`, LABEL_COLOR
  2. description — `lang::weather_description(code)`, `font_label`, white — only if
     `week_show_desc(w)`; hidden below 56px island width (at MIN_W=320 islands are 38px →
     hidden; at default 480 they are 61px → shown, ellipsized)
  3. temps — `format!("{:.0}° / {:.0}°", t_min, t_max)`, **`font_status`** (larger, hierarchy),
     white
  4. precip — `format!("{}%", precip_pct)`, `font_label`, `precip_color(precip_pct)`
- All four slots use a NEW centered no-wrap ellipsis format (§3.3); worst case at
  MIN_W=320 + Large the day label/temps ellipsize — accepted degradation, no overflow.
- Row hairlines: deleted (borders replace them).

## 3. 24-HOUR GRAPH (forecast.rs draw_graph + weather.rs + lang)

### 3.1 Data — `src\weather.rs`
- L13 `HOURLY_COUNT: usize = 12` → **24**. L272 doc → "Next 24 city-local hours".
- URL already `forecast_days=2` (48 slots) — after the local-now cutoff ≥ 25 slots remain at
  any hour of day, so 24 is always obtainable. No URL change.
- New test `hourly_count_is_24` locks the constant.

### 3.2 Render — `draw_graph` (forecast.rs:487-622)
- Hour labels (L616-621) and precip % texts (L604-614): draw only when `i % step == 0`,
  `step = hour_label_step(spacing)` = `max(1, ceil(56.0/spacing))`. Pure fn + test.
  Bars (L604-610) and curve points stay at every point; `bar_w` already adapts
  (`min(9, spacing*0.45)`).
- `pad_left` scales: `34.0 * text_scale` so the bigger Y-axis labels never sit on the plot
  (fixed 34 clips at Medium/Large).
- Min/max annotation offset scales: `py - 16.0 * text_scale`.
- `LABEL_HEIGHT`/`PRECIP_BAND_HEIGHT` stay fixed (16/30): digits have no descenders, so even
  Large fonts fit the 15px label row; scaling them would re-flow the shipped band geometry
  for no gain. Accepted tradeoff (≤3px of empty box clipped at Large, no glyph loss).
- `DAILY_BTN_W` 64 → **72**: "24 hours" at Large (13.1pt) needs ~60px + padding.
  `daily_btn_rect` and both header-narrowing rects derive from it automatically.
- Header string uses the renamed `next_24_hours` field ("Next 24 hours").
- Doc comments on `ForecastPayload`/worker updated from 12-hour wording to 24-hour.

### 3.3 `src\ui\gdip.rs` (forecast task owns it — only consumer)
Add `StringFormat::new_center_no_wrap_ellipsis()` — copy of
`new_no_wrap_ellipsis()` (gdip.rs:330-342) with `ALIGN_CENTER` line-align kept NEAR… set
BOTH aligns to CENTER. Flags identical (NoWrap 4096, EllipsisCharacter).

### 3.4 Language — `src\lang.rs`
- New field `lbl_graph_text_size`: EN "Graph text size", TR "Grafik metni boyutu"
  (matches lbl_graph_bold wording).
- Values updated to 24: `btn_12h` → "24 hours"/"24 saat", `next_12_hours` →
  "Next 24 hours"/"Sonraki 24 saat".
- Field RENAME `btn_12h`→`btn_24h`, `next_12_hours`→`next_24_hours` happens in the SAME
  task that updates forecast.rs (atomic; an interim tree with renamed fields but old
  forecast.rs does not compile). Only forecast.rs consumes them (verified by grep).
- Extend `tr_fields_are_non_empty` / `new_fields_non_empty_in_both_en_and_tr` with the new
  field; no new test functions.

## 4. GRAPH TEXT SIZE — `src\config.rs` + settings row + Forecast::new

### 4.1 `src\config.rs`
- `pub const GRAPH_TEXT_SCALES: [f32; 3] = [1.0, 1.35, 1.75];`
- Field `pub graph_text_scale: f32` (serde: covered by the struct-level `#[serde(default)]`,
  so a missing key in an old settings.json loads the Default — exactly like graph_text_bold).
  `Default` = **1.35** (Medium).
- `sanitize()`: snap to the nearest entry of GRAPH_TEXT_SCALES (same nearest-loop shape as
  settings.rs `nearest_scale`); out-of-range/NaN hand-edits land on a legal value.
- Test `graph_text_scale_default_and_sanitize`: missing key → 1.35; `9.9` → 1.75;
  `0.5` → 1.0; explicit `1.35` round-trips.

### 4.2 `src\ui\settings.rs` (T5 — also owns §1 fix and §5 alignment)
- New id `const ID_GRAPH_TEXT: i32 = 1017;` (1016 is the current max).
- New row inserted AFTER the "Graph scale" row (settings.rs:341-348), BEFORE "Interface
  size" — graph settings grouped:
  `lbl(lbl_graph_text_size, inner_left, y, LABEL_W)` + `combo_at(ID_GRAPH_TEXT,
  CTRL_RIGHT - SMALL_W, y, SMALL_W)` filled with the localized `small/medium/large`
  (language-combo pattern), then `y += ROW_H;`.
- `load_values`: `nearest_text_scale(cfg.graph_text_scale)` (new helper beside
  `nearest_scale`) → `combo_set`.
- `save`: read `combo_sel(ID_GRAPH_TEXT)`; valid index → `GRAPH_TEXT_SCALES[i]`, else keep
  the current cfg value; assign `cfg.graph_text_scale` before `sanitize()`.
- `relabel_controls`: **the `label_texts` array is zipped by index with `label_hwnds`
  (settings.rs:509-521) — insert `t.lbl_graph_text_size` between `lbl_graph_scale` and
  `lbl_ui_size`, matching the new creation order (9 labels).** Wrong order = every label
  below the insertion point shows the wrong text after a language change. Also rebuild the
  ID_GRAPH_TEXT combo items on relabel (clear → re-add localized small/medium/large →
  restore sel), like the language combo.

### 4.3 Wiring — `src\ui\forecast.rs` + `src\app.rs`
- `Forecast::new` gains `text_scale: f32` (after `bold`). Font creation (forecast.rs:183-186):
  `Font::new_pt("Segoe UI", <pt> * text_scale, style)` for all four fonts; bold logic
  unchanged. Store `text_scale` on the struct (draw_graph uses it for pad_left/annotation).
- `app.rs` `toggle_forecast` call site (app.rs:171-180): add `self.cfg.graph_text_scale,`.
  Signature change and call-site update land in the SAME task (atomic compile).

## 5. SETTINGS ALIGNMENT RULE (T5)

One rule: **labels left at `inner_left` (36); every control's right edge at
`CTRL_RIGHT`** — new `const CTRL_RIGHT: i32 = 16 + (CLIENT_W - 32) - 40;` (= 529, the
card's inner right edge; today's `inner_right` local, hoisted to a const so
`resize_self_labelled` can use it).
- Already conforming (no change): city edit, offset edits, font combo, font-size edit,
  graph-scale combo, language combo, and the new text-size combo.
- Move to the rule: ui-size button trio (`x = CTRL_RIGHT - (3*88 + 2*10)` = 245), pill
  toggle (`x = CTRL_RIGHT - pill_w`), bold toggle (`x = CTRL_RIGHT - bold_w`).
- `resize_self_labelled` (settings.rs:551-567): after measuring `w`, set
  `x = CTRL_RIGHT - w` (preserve the current y) — right edge fixed, not the left edge.
  Used by both toggles on language relabel.
- Self-labelled width clamp: `(measure + 24).clamp(0, CTRL_RIGHT - 220)` (never runs under
  the label column).
- `CTRL_X` becomes unused → remove the const (the 0-warning gate enforces it).
- Overlap fix from §1 is part of this task; final geometry (logical px): pill 684,
  bold 734, card2 368..786, tip 808..840, Save/Cancel 854..890, CLIENT_H 922 (32px margin).

## 6. TEST PLAN

Baseline 47 → wave 1 gate **49** → final gate **52 passed, 0 failed**.
- forecast.rs: −`week_row_h_fits_window`; +`hour_label_step_thresholds`
  (step(56.0)=1, step(40.0)=2, step(28.0)=2, step(18.78)=3, step(14.0)=4, step(8.0)=7);
  +`week_island_geometry` (cw=480: w≈61.143, island 6 right edge = 472.0 = cw−8;
  cw=320: w≈38.286, right edge 312.0; w > 0; 7w + 6*6 + 2*8 == cw within 0.01);
  +`week_columns_desc_threshold_and_centering` (show_desc 55.9=false, 56.0=true;
  block_start(202, 24.3, 4)≈52.4; block_start(100, 24.3, 4)=2.0 clamp; slots=3 case);
  +`graph_label_width_report` (measures "14:00"/"100%" per scale via a 1×1 measure bitmap,
  prints for LOG.md, soft-asserts ≤ 56px — same pattern as
  `worst_case_header_length_report`; drop the assert, keep the print, if GDI+ measuring
  proves flaky).
- weather.rs: +`hourly_count_is_24`. config.rs: +`graph_text_scale_default_and_sanitize`.
- lang.rs: assertions extended inside two existing tests (no new fns).
- `worst_case_header_length_report`: unchanged logic; the renamed field value is 1 char
  longer, assertion `≤ u16_len + 40` still passes.
- Gates: `cargo check --all-targets` **0 warnings**; `cargo test` **52/0**;
  `cargo build --release` succeeds; `Cargo.toml` unchanged.

## 7. INVARIANTS

1. One payload, freed exactly once: `WM_FORECAST_RESULT` `Box::from_raw` as
   `ForecastPayload` in app.rs regardless of `alive()` (unchanged).
2. Switch stays local: `toggle_view` never posts/closes/fetches; `switch_enabled()` gates
   draw, press, release, cursor (unchanged).
3. `precip_color` remains the single threshold source (graph bars, thinned precip texts,
   week precip slot).
4. Settings: no two interactive controls overlap; every control right edge = CTRL_RIGHT,
   every label left edge = inner_left — enforced by build() math; the relabel path
   preserves the right edge via `resize_self_labelled` (manual MS2 check after a language
   switch).
5. `label_texts` array order == label creation order (index-zipped) — enforced by the MS2
   manual language-switch check (a wrong order mislabels every row below it visibly).
6. Old settings.json (no `graph_text_scale` key) never fails to load and yields 1.35 —
   enforced by `graph_text_scale_default_and_sanitize`.
7. The graph renders any hours count ≥ 1 (thinning adapts; `spacing` guards n=1) and the
   week view renders any days count 1..=7 at any client size ≥ MIN_W/MIN_H; nothing draws
   outside the client rect except the accepted ≤3px label-box clip at Large.
8. No new crates; no new windows features; `Cargo.toml` unchanged.
9. ID 1017 is unique; `WM_DAILY_*` numbers stay unused.

## 8. FAILURE AND CONTINUITY

- `Forecast::new` signature change + app.rs call site land in one task (T4) — no dispatched
  tree state has a broken compile. Same for the lang field rename + forecast.rs uses.
- `graph_text_scale` is additive serde: old binaries ignore the new key (forward-safe);
  new binary + old file → default 1.35. Rollback = revert commits; no data migration.
- If the user rejects the bigger default: change `Default` to 1.0 — one line, no schema
  change, all other math holds.
- Wave 1 is a shippable rollback point (24h data + labels + config field); wave 2 is
  rendering polish only.
- If GDI+ measuring in `graph_label_width_report` is flaky in test runs, the coder keeps
  the print and drops the assert (recorded in LOG.md) — count stays 52 either way.

## 9. SEQUENCES (simulated)

1. Default 480×240, Medium, 7 days: 7 islands w=61.14, x=8+i·67.14, right edge 472=cw−8 ✓;
   island h=202; block line_h 24.3 × 4 slots = 97.2, start 84.4 — centered ✓; desc shown
   (61.14 ≥ 56) and ellipsized ("Rain showers" ≈ 80px → ~55px + …); temps in font_status
   ≈ 55px ≤ 61 ✓. Graph: pad_left 45.9, plot_w 420.1, spacing 18.26 → step 4 → labels
   0,4,8,…,20 (73px apart, ~36px wide) — no collisions.
2. Adverse — MIN 320×190 + Large: islands 38.29px → desc hidden, 3 slots, line_h 31.5,
   block 94.5 ≤ island 152 ✓; day label/temps ellipsize hard (accepted). Graph: pad_left
   59.5, spacing 17.67 → step 4, 70.7px apart, ~48px labels ✓.
3. Adverse — old settings.json: loads, scale 1.35, next popup bigger ✓. Hand-edited 9.9 →
   sanitize → 1.75 ✓.
4. Adverse — language switch to TR after changes: 9 labels relabel in order; pill/bold
   buttons re-measured and right-aligned (TR pill ≈ 234px ≤ clamp 309); no overlap (rows
   50px apart, buttons 32px).
5. Adverse — daily-only payload (hours empty): Week view, islands drawn, no button —
   unchanged. Hourly-only: Graph, 24 points, thinned labels ✓.
6. Adverse — resize while Week open: WM_SIZE → render_frame → draw_week recomputes from
   live cw/ch; MINMAXINFO floors 320×190 ✓.

## 10. NOT DOING

- No live re-font of an open popup on Save; no pill font changes; no per-day click/hover;
  no scaling of LABEL_HEIGHT/PRECIP_BAND_HEIGHT; no theme-driven popup; no README/KNOWN_
  ISSUES edits by coders (orchestrator docs); no new lang fields beyond
  `lbl_graph_text_size`.

## 11. DECISIONS NEEDED FROM USER

None. All open items resolved above; the only judgement calls (default 1.35, step floor
56px, right-edge alignment, CLIENT_H 922) are stated with their one-line rollback.
