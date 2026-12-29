# SPEC — Graph popup gains a 7-day view (replaces the separate 7-day window)

Baseline (verified 2026-12-29 at HEAD `b813446`, clean except `docs/CHANGES.md`):
`cargo check --all-targets` → **0 warnings**; `cargo test` → **44 passed / 0 failed**
(lib 44; the two other result lines report 0 tests each).

Source of truth: `docs/CHANGES.md` 2026-12-29 entry (user, verbatim): "It doesn't match
with the general theme of the app. Instead Use the same graph popup but switch the view to
7 day forecast, should be able to switch back and forth between the 2 view."

Shipped features A (precip colors), B (bold text), C-data (get_daily/daily_from_json,
DailyEntry, DAILY_COUNT, lang fields) stay. C-window (separate `WeatherPillDaily` popup)
is removed.

## 0. ASSUMPTIONS (reject in one pass)

1. `[decided]` Remove the separate daily window entirely. No second popup, ever.
2. `[decided]` The graph popup (`src/ui/forecast.rs`) holds two views: `Graph` (12-hour,
   existing) and `Week` (7-day list). Same window, same size, same palette.
3. `[decided]` Toggle = the existing top-right button (64×20 at `(cw-72, 4)`). Label shows
   the **other** view: `7 days` / `7 gün` in Graph view; `12 hours` / `12 saat` in Week view.
4. `[assumed]` Fetch timing: **both hourly and daily are fetched on graph open**, in one
   worker thread (hourly, then daily), delivered as ONE payload. Reason (one line): the
   switch is then instant with no loading state and no new message; costs one extra HTTP
   round-trip on the first graph paint and one extra request per open even if never
   switched.
5. `[assumed]` View is per-open state: every graph open starts in `Graph`. Not persisted.
6. `[assumed]` Switching never closes the window and never re-fetches.
7. `[assumed]` Week rows: day label (`Today`/`Bugün`, else `Tue 30`), localised description,
   `min° / max°`, `precip%` coloured with `precip_color`. Header `7-Day Forecast — {city}`.
8. `[assumed]` Any click on the window body (not the button, not the grip) closes it in
   BOTH views (unchanged close-on-click rule). Esc closes (unchanged).
9. `[assumed]` Week view has no hover, no per-row click, no °C unit label.

## 1. CHANGES VS SHIPPED STATE (HEAD b813446) — touch points

### 1.1 Delete
- `src\ui\daily.rs` — whole file (window, render, tests). Its 3 pure label tests move to
  `forecast.rs` tests (§4), unchanged names.
- `src\ui\mod.rs:2` — `pub mod daily;`.

### 1.2 `src\ui\forecast.rs`
- L32-33 `WM_DAILY_OPEN` const — **delete** (no daily message any more).
- L29-31 `WM_GRAPH_SIZE`, `WM_FORECAST_RESULT` — keep; `WM_FORECAST_RESULT` now carries a
  `ForecastPayload` (§2).
- L38-39 `DAILY_BTN_W/H` — keep (button geometry).
- L35-41 add `const WEEK_TOP: i32 = 32;`.
- L72-90 struct `Forecast`: add `days: Vec<DailyEntry>`, `view: ForecastView`.
  `ForecastView` = `enum { Graph, Week }` (private, `Copy`, `PartialEq`).
- L92-164 `Forecast::new`: **signature unchanged** (bold already present). Worker
  (L149-163): call `client.get_hourly(&city)` then `client.get_daily(&city)`, post
  `Box::into_raw(Box::new(ForecastPayload { hours, days }))` as lparam of
  `WM_FORECAST_RESULT`. Init `view: ForecastView::Graph`, `days: Vec::new()`.
- L171-178 `set_hours` → **replace** with `pub fn set_forecast(&mut self, p: ForecastPayload)`:
  sets hours/days; if both empty → `status = no_forecast`; `render_frame`; `invalidate`.
- L206-214 `daily_btn_rect` / `in_daily_btn` — keep names, unchanged geometry.
- L257-281 `render_frame` — dispatch on `effective_view()` (§3.2) instead of
  `hours.is_empty()`. `None` → centred status (as today). `Graph` → `draw_graph` + grip.
  `Week` → `draw_week` + grip.
- L346-348 header + `°C` in `draw_graph`: unchanged, except the button label is chosen by
  view (§3.1). L350-360 button draw: draw iff `switch_enabled()` (both lists non-empty).
- L483 `WM_LBUTTONDOWN`: `down_in_btn = self.switch_enabled() && self.in_daily_btn(x,y)`.
- L492-507 `WM_LBUTTONUP`: `was_btn && in_daily_btn` → `self.toggle_view()` (no PostMessage);
  else → `close_graph()`. Grip branch unchanged.
- L516 `WM_SETCURSOR`: guard `!self.hours.is_empty()` → `self.switch_enabled()`.
- L547-590 tests: keep existing three; add the moved tests (§4) and two new ones.

### 1.3 `src\app.rs` (HEAD line refs)
- L8 `use crate::ui::daily::{...}` — delete.
- L9 `WM_DAILY_OPEN` import — delete; add `ForecastPayload` to the forecast import.
- L16 `DailyEntry` import — delete (keep `WeatherInfo`, `Client`).
- L71 field `daily: Option<Box<Daily>>` — delete. L101 `daily: None,` — delete.
- L168 and L172 in `toggle_forecast` (`self.daily = None;`) — delete both lines.
- L189-216 `open_daily()` — delete whole method.
- L427 (pill-off branch `CMD_TOGGLE_PILL`), L492 (`exit`), L586 (`WM_GRAPH_SIZE`),
  L624 (`WM_WIDGET_FULLSCREEN`) — delete each `self.daily = None;` line. Keep the
  `self.forecast` lines beside them untouched.
- L549-558 `WM_FORECAST_RESULT`: `Box::from_raw(lparam.0 as *mut ForecastPayload)`,
  `f.set_forecast(*p)` inside the existing `alive()` guard.
- L559-576 arms `WM_DAILY_OPEN`, `WM_DAILY_RESULT`, `WM_DAILY_CLOSED` — delete.

### 1.4 Unchanged
- `src\weather.rs` (DAILY_COUNT, DailyEntry, daily_from_json, get_daily, tests).
- `src\lang.rs` except §3.3 (one new field). `src\config.rs`, `src\ui\settings.rs`.
- `precip_color` stays in `forecast.rs` (only consumer now).

## 2. MESSAGE AND PAYLOAD

- One message only: `WM_FORECAST_RESULT = WM_APP + 12` (existing).
- Payload type changes from `Box<Vec<HourlyEntry>>` to `Box<ForecastPayload>`:
  ```rust
  pub struct ForecastPayload { pub hours: Vec<HourlyEntry>, pub days: Vec<DailyEntry> }
  ```
  defined `pub` in `forecast.rs`, imports `DailyEntry` from `crate::weather`.
- **Atomic landing (hard rule):** the type change in `forecast.rs` and the `app.rs`
  `Box::from_raw` cast must land in the same tree state. Mismatched types = UB on
  `Box::from_raw`. Gate only after both.
- Removed messages: `WM_DAILY_OPEN` (WM_APP+16), `WM_DAILY_RESULT` (+14), `WM_DAILY_CLOSED`
  (+15). Those numbers are free again; do not reuse them.
- Switching is local: no PostMessage, no app involvement.

## 3. VIEW MODEL, TOGGLE, LAYOUT

### 3.1 Toggle control (drawn in the header row)
- Geometry unchanged: `daily_btn_rect()` = `(cw - 64 - 8, 4, 64, 20)`, rounded 4px,
  AXIS border + GRID fill, centred text in `font_label`.
- Visible iff `switch_enabled()` = `!hours.is_empty() && !days.is_empty()`.
- Label: `Graph` view → `btn_7day`; `Week` view → `btn_12h` (new, §3.3).
- Hit-test: press inside rect sets `down_in_btn`; release inside rect → `toggle_view()`.
  Press in button + release outside → falls through to `close_graph()` (standard cancel
  semantics, unchanged).
- Cursor: `IDC_HAND` over the button while `switch_enabled()` (unchanged shape).

### 3.2 State model (pure function, unit-tested)
```rust
fn effective_view(view: ForecastView, has_hours: bool, has_days: bool) -> Option<ForecastView>
```
- `(false,false,_)` → `None` (status text: loading before payload, `no_forecast` after an
  empty payload).
- `(true,false,_)` → `Some(Graph)` (daily failed: graph only, no button).
- `(false,true,_)` → `Some(Week)` (hourly failed: week only, no button).
- `(true,true,v)` → `Some(v)`.
- `toggle_view()`: flips `self.view`, then `render_frame()` + `invalidate()`. No effect when
  `!switch_enabled()` (the button is not drawn then; the hit-test is gated).

Transitions:
- `loading` (`view=Graph`, lists empty, status loading) → payload arrives → `data`
  (effective view chosen by §3.2). Empty payload → `none` (status no_forecast).
- `Graph` ⇄ `Week` only via the button, only when both lists non-empty. Window identity,
  size, and grip are untouched by a switch.
- Any close path (body click, Esc, WM_CLOSE, pill off, fullscreen, exit) destroys the window.
  No daily state exists outside the forecast any more → no app-side cleanup needed.

### 3.3 Language
- New field `btn_12h: &'static str` in `Texts` (EN `"12 hours"`, TR `"12 saat"`).
  Reuse: `daily_title`, `today`, `day_*`, `loading_forecast`, `no_forecast`,
  `btn_7day`, `weather_description`.

### 3.4 Week view render (`draw_week`, new fn in forecast.rs)
Client `cw × ch` (raw px; same convention as the graph):
- Header: `format!("{} — {}", daily_title, city)` at `rectf(14, 5, cw - 14 - 14 - DAILY_BTN_W - 10, 20)`,
  `font_header`, `LABEL_COLOR`, near/center. Rect narrowed so it never runs under the button.
- Separator: `GRID` line y=28, x 14 → cw-14.
- Rows i in 0..7 (only `days` present): `row_h = week_row_h(ch)`, `top = WEEK_TOP + i*row_h`,
  text y = `top + (row_h - 16)/2`, height 16.
  - Day: `rectf(14, ty, 96, 16)` near, `LABEL_COLOR`. Row 0 → `today`, else `row_label` (§4).
  - Description (only if `cw >= 360`): `rectf(112, ty, cw - 268, 16)` near,
    `lang::weather_description(code)`, `0xFFFFFFFF`, **no wrap + ellipsis** (see 3.5).
  - Temps: `rectf(cw - 14 - 46 - 90, ty, 90, 16)` far,
    `format!("{:.0}° / {:.0}°", t_min, t_max)`, `0xFFFFFFFF`.
  - Precip: `rectf(cw - 14 - 40, ty, 40, 16)` far, `format!("{}%", precip_pct)`,
    `precip_color(precip_pct)`.
  - Hairline `GRID` at `top + row_h - 1`, x 14 → cw-14.
- Row fonts: `font_label` (7.5pt) for all row text — the 22px row at min height needs it.
- Min size check: `MIN_W=320`, `MIN_H=190` (existing). At 190 high `week_row_h = 22`; at 240 (default) `29`.

`week_row_h(ch: i32) -> i32 = ((ch - WEEK_TOP - 4) / 7).max(16)`.
Column math at default 480 wide: desc 212 px, temps 330-420, precip 426-466.

### 3.5 Text fit — the one manual-risk item
- `StringFormat::new(ALIGN_NEAR, ALIGN_CENTER)` wraps. A worst-case TR description
  (`"Dolu yağışlı gök gürültülü fırtına"`, 33 chars) at 212 px may wrap into the next row.
- Required: the description uses a no-wrap format with ellipsis trimming. First check
  `src\ui\gdip.rs:315-330` for a flags/trimming API; if absent, add
  `StringFormat::new_no_wrap_ellipsis()` **in `gdip.rs`** (owned by the forecast task; it is
  the only extra file, and nothing else imports it yet).
- Acceptance: at 480 w and at 360 w the longest TR description stays on one line.

## 4. TEST PLAN

Lib tests after: **46 passed, 0 failed** (baseline 44).
- Moved from `daily.rs` into `forecast.rs` tests (names kept, same asserts):
  `row_zero_label_is_today_per_lang`, `later_rows_use_weekday_and_day_number`,
  `weekday_mapping_is_locked`. Functions `row_label`, `weekday_label` move with them.
  (net 0)
- New: `effective_view_matrix` — the 4 rows of §3.2 + `Week` preserved when both present.
- New: `week_row_h_fits_window` — `week_row_h(190)==22`, `week_row_h(240)==29`,
  `week_row_h(100)==16` (clamp).
- Existing `precip_color_thresholds`, `utf16_roundtrip_lossless`,
  `worst_case_header_length_report` — unchanged.
- `lang.rs`: extend the existing non-empty tests with `btn_12h` for EN and TR (no new fn).
- `weather.rs` daily tests: unchanged.
- Gates: `cargo check --all-targets` **0 warnings**; `cargo test` **46 passed, 0 failed**;
  `cargo build --release` succeeds; `Cargo.toml` unchanged.
- Manual (record in LOG): see ROADMAP MS1 Done-when.

## 5. INVARIANTS

1. One payload, freed exactly once: `WM_FORECAST_RESULT` lparam is `Box::from_raw` as
   `ForecastPayload` in the app arm regardless of `alive()` (existing rule, new type).
2. Switch is local: `toggle_view` never posts, never closes, never fetches.
3. `switch_enabled()` gates draw, press, release, and cursor from the same predicate.
4. Close-on-any-click preserved: body click closes in both views; only the button toggles.
5. `precip_color` is the single threshold source (graph bars and week rows).
6. No new crates, no new windows features, `Cargo.toml` unchanged.
7. `WM_DAILY_*` numbers are not reused.

## 6. LOGIC — sequences

Sequence 1 (happy): pill click → `toggle_forecast` → `Forecast::new` (loading) → worker:
hourly ✔, daily ✔ → one payload → `set_forecast` → `effective_view = Graph` → button
shows "7 days" → click (press+release in rect) → `toggle_view` → Week, button shows
"12 hours", 7 rows repainted, same window → click button → Graph → click body → close.

Sequence 2 (adverse — daily failed): payload `days=[]` → `effective_view = Graph`,
no button; graph works; body click closes. No stuck state.

Sequence 3 (adverse — hourly failed, daily ok): `hours=[]` → `Week` only, no button,
status none; body click closes.

Sequence 4 (adverse — click during loading): no payload → `switch_enabled()=false` → press
on the (undrawn) button area falls through to body logic → close (as today).

Sequence 5 (adverse — stalled network): the worker runs hourly then daily; if
`get_daily` stalls, the hourly data (already fetched) is still **not** delivered until the
daily call returns. Verified: `net::get_string` sets 8 s WinHTTP timeouts
(`src\net.rs:60`), so worst-case added latency is bounded (~16 s). Accepted; no split.

Sequence 6 (adverse — switch while resizing): grip drag → `WM_SIZE` → `render_frame`
uses the current `view` → no reset; the grip branch never toggles.

## 7. NOT DOING

- No separate window, no second popup, no daily message, no `Daily` struct.
- No persistence of the view choice; no per-row click; no hover on the button.
- No change to `settings.rs`, `config.rs`, `weather.rs`, `Cargo.toml`.
- No emoji/icons; no month names; no resize/position logic beyond the existing graph.

## 8. DECISIONS NEEDED FROM USER

None. All open items are resolved above or are verification gates (§5 Sequence 5).
