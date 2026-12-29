# ROADMAP — Precip threshold colors + Bold graph text + 7-day forecast popup

Gate commands (every milestone): `cargo check --all-targets` (0 warnings) and
`cargo test` (0 failures). Baseline verified 2026-12-29 at HEAD `6f282f7` (v0.1.6),
clean tree: **35 passed / 0 failed**. (The dispatch's "24 tests" is stale — v0.1.5's
language feature shipped with its tests; 35 is the real green number.)
Target counts: MS1=39, MS2=40, MS3=40, MS4=41.

Shipped prior work (kept for history, do not re-run): M1-M11 of the previous
roadmap — TR/EN localization, pill toggle, invisible-capsule pill, save-stay-open
settings — all live at HEAD v0.1.6.

Detailed design + exact seams: `docs/SPEC.md` (all file:line references there).

## MS1 — Data layer: config field, lang strings, daily fetch/parse (T1, T2, T3 — parallel)

Files: `src\config.rs`, `src\lang.rs`, `src\weather.rs`. Disjoint — parallel.

- config.rs: `graph_text_bold: bool` (Default false, container `#[serde(default)`
  covers missing keys), no sanitize arm (bools untouched).
- lang.rs: 11 new `Texts` fields EN+TR exactly per SPEC §4 table
  (`lbl_graph_bold`, `btn_7day`, `daily_title`, `today`, `day_mon..day_sun`).
- weather.rs: `DAILY_COUNT=7`, `DailyEntry` struct, pure `daily_from_json(root)`
  parser (missing daily → empty; missing temp → skip day; null precip → 0),
  `get_daily(city)` hitting the verified URL (SPEC §3.1).

Done when:
- `cargo check --all-targets` warning-free.
- `cargo test` **39 passed, 0 failed** (35 + 3 new test fns: config
  default/round-trip; lang both-language non-empty for the 11 new fields; weather
  canned-payload parse — fixture = the live Istanbul response in SPEC, asserting 7
  entries with rd of 2026-12-29, code 61, 10.3/5.1/100 — plus a null/missing-fields
  variant).
- The legacy 0.1.4 JSON fixture still loads with `graph_text_bold == false`
  (extends the existing legacy test).
- Existing 35 tests untouched and green.

## MS2 — FEATURE A: precipitation threshold colors (T5, forecast.rs part 1)

Files: `src\ui\forecast.rs` (colors + `precip_color` only in this milestone's
commit). Can land together with T4/T5 as one wave, but the colors are independently
verifiable.

- Constants `PRECIP_BLUE/YELLOW/ORANGE/RED` (SPEC §1) + `pub fn precip_color(pct: i32) -> u32`
  (clamp 0..100; <5 blue, 5-24 yellow, 25-49 orange, >=50 red).
- Bar loop (forecast.rs:382-392) brushes `precip_color(pct)`; alpha ramp removed;
  `%` label color unchanged (`PRECIP_TEXT`).

Done when:
- `cargo check --all-targets` warning-free.
- `cargo test` **40 passed, 0 failed** (new `precip_color` boundary test: 0/4 blue,
  5/24 yellow, 25/49 orange, 50/100 red, -5 blue, 120 red).
- Manual smoke (record in LOG): open the graph with rainy hours — bars show
  mixed yellow/orange/red by %; 0% hours draw no bar, "0%" label still blue;
  old alpha-fade look gone.
- Manual: no other graph element (line, points, grid, labels) changed.

## MS3 — FEATURE B: bold graph text (T4 settings.rs + T6a app.rs minimal)

Files: `src\ui\settings.rs` (toggle row), `src\app.rs` (one-line pass-through).
T4 parallel with MS2's forecast task; T6a after T5 lands (needs the new
`Forecast::new` signature).

- settings.rs: `ID_GRAPH_BOLD=1016` self-labelled toggle row after show-pill
  (Appearance card), `bold_sel`, load/save/`WM_COMMAND`/`WM_DRAWITEM`/relabel/
  resize per SPEC §2.4; `CLIENT_H` 872 → 922.
- forecast.rs part 2 (T5): `bold: bool` param on `Forecast::new`; label/status/precip
  fonts take `STYLE_BOLD` iff bold (header stays bold).
- app.rs (T6a): `toggle_forecast` passes `self.cfg.graph_text_bold`.

Done when:
- `cargo check --all-targets` warning-free; `cargo test` **40 passed, 0 failed**
  (no new tests; persistence is already covered by MS1's config test).
- Manual: Settings → Appearance shows "Graph text bold"/"Grafik metni kalın" toggle
  under the pill row; Save persists (settings.json gains `graph_text_bold`); dialog
  at 100% and 150% DPI shows all rows + Save/Cancel + wrapped tip, nothing clipped.
- Manual: toggle ON → Save → click pill → graph axis labels, status, precip % and
  hour labels render bold (header was already bold); toggle OFF → next open regular.
- Manual: live language switch (EN↔TR Save) relabels the bold button too, width
  re-measured, no clipping.
- Manual: old settings.json (backup pre-feature) loads, bold stays OFF.
- Manual: popup open during settings Save keeps its fonts until reopened (accepted
  activation model, SPEC §2.4).

## MS4 — FEATURE C: 7-day forecast popup (T6b daily.rs+mod.rs, then T7 app.rs)

Files: `src\ui\daily.rs` (new), `src\ui\mod.rs` (+`pub mod daily;`),
`src\app.rs` (wiring; strictly after T6a — same file). Order: T6b may start as soon
as T5 lands (needs `precip_color`); T7 last.

- forecast.rs part 3 (T5): "7 days" button top-right (64×20, rounded, GRID fill /
  AXIS border), header rect narrowed by 74 px, "°C" moved left of the button,
  `down_in_btn` press+release hit-test posting `WM_DAILY_OPEN`, `IDC_HAND` cursor
  over the button (SPEC §3.3).
- daily.rs: full popup per SPEC §3.4 — fixed 500×260 layered toolwindow above the
  graph, header "7-Day Forecast — {city}", 7 rows (Today / "Tue 30", localised
  weather description, "5° / 11°", threshold-colored "%"), click/Esc closes,
  `WM_DAILY_RESULT`/`WM_DAILY_CLOSED` = `WM_APP+14/+15` (13 is taken by
  `WM_WIDGET_FULLSCREEN`).
- app.rs (T7): `daily: Option<Box<Daily>>`, `open_daily()` (settings_open guard,
  toggle semantics, anchor = live forecast → widget → default), three message arms,
  daily cleared at all four graph-close sites (`WM_GRAPH_SIZE`, pill-off
  `CMD_TOGGLE_PILL`, `WM_WIDGET_FULLSCREEN`, `exit`).

Done when:
- `cargo check --all-targets` warning-free.
- `cargo test` **41 passed, 0 failed** (new daily.rs test: row-0 label is
  Today/Bugün, later rows "Tue 30"-style weekday+day; locks the weekday mapping via
  `Date::new(2026,12,29).weekday() == 2` (Tuesday) and the
  Sun..Sat → `day_sun..day_sat` array).
- Manual: with the graph open and loaded, click "7 days" → popup appears **above**
  the graph, header shows title + city, 7 rows with real data; precip % text colors
  match the graph bars' thresholds for the same values.
- Manual: click anywhere in the daily popup or press Esc → only it closes; the
  graph stays. Click "7 days" again → it reopens (fresh fetch, brief loading).
- Manual: click "7 days" twice quickly → popup opens then closes; never two popups.
- Manual: close the graph (click body / pill toggle / hide pill via menu / fullscreen
  app over the pill) → the daily popup closes with it.
- Manual: kill the network (or set an invalid city), open daily → "No forecast
  available"/"Tahmin yok" centered; recover by retrying after restoring the network.
- Manual: button click while the graph shows "Loading forecast..." does nothing
  (button is not drawn in the empty state and the hit-test is suppressed).
- `cargo build --release` succeeds; Cargo.toml unchanged (no new deps — gate).
