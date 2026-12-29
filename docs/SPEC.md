# SPEC — Precip threshold colors + Bold graph text + 7-day forecast popup

Baseline (verified 2026-12-29, not assumed): HEAD `6f282f7` (v0.1.6), clean tree;
`cargo check --all-targets` → **0 warnings**; `cargo test` → **35 passed / 0 failed**
(lib tests; main 0; doc-tests 0). The dispatch's "24 tests" is stale — the
Turkish/English language feature (v0.1.5) already shipped and added tests.

Shipped history (do not re-plan): TR/EN localization, pill toggle, invisible-capsule
pill, save-stay-open settings — all live at HEAD and covered by the 35 tests.

Three new features, all against the existing surfaces:

- **A** — Precipitation bars in the graph popup get fixed threshold colors:
  `<5%` blue, `5–24%` yellow, `25–49%` orange, `>=50%` red.
- **B** — Settings toggle "Graph text bold": the graph popup's (and 7-day popup's)
  text fonts render bold.
- **C** — A button inside the graph popup opens a second popup with a 7-day
  forecast: per day weather type, min/max temperature, expected precipitation %.

API support **verified live** (2026-12-29, Istanbul coords):
`https://api.open-meteo.com/v1/forecast?latitude=..&longitude=..&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max&forecast_days=7&timezone=auto`
returns `daily.time` (["2026-12-29",…7 dates]), `daily.weather_code` ([61,2,3,…]),
`daily.temperature_2m_max` / `_min` (°C floats), `daily.precipitation_probability_max`
(% ints). Same host/geocode path the app already uses (`weather.rs:221` hourly URL).
No new API keys, no new crates.

## ASSUMPTIONS (reject in one pass)

1. `[assumed]` Threshold boundaries: `pct >= 50` red, `>= 25` orange, `>= 5` yellow,
   else blue (0–4 blue). Matches the user's "above 25 orange, 50 becomes red, above 5
   yellow, below 5 blue".
2. `[assumed]` Only the **bars** change color; the small `%` numeric labels above the
   bars keep the existing `PRECIP_TEXT` blue. Bars become fully opaque (alpha 255) —
   the current per-pct alpha ramp (forecast.rs:386) is dropped.
3. `[assumed]` Bold default **OFF**; affects the graph's label/status/precip fonts
   (the header is already bold and stays bold); applies to the 7-day popup's row text
   too (it is a forecast-graph-family surface). Takes effect on the next popup open
   (popups are rebuilt per click — same activation model as the language feature).
4. `[assumed]` The 7-day button is drawn into the graph's GDI+ buffer at the
   **top-right** corner ("7 days" / "7 gün"); press **and** release inside the rect
   triggers it (grip-style `down_in_*` tracking). Clicking it does NOT close the
   graph; it toggles the 7-day popup. The graph header rect is narrowed so the button
   never overlaps header text; the "°C" unit label moves left of the button.
5. `[assumed]` 7-day popup: separate `WS_POPUP` toolwindow, fixed 500×260 raw px (same
   px conventions as the graph's default 480×240), positioned above the graph window
   (mirrors `place_above_owner`, forecast.rs:154-170). Any click inside it or Esc
   closes it. Not resizable, size not persisted.
6. `[assumed]` Day rows: row 0 labelled "Today"/"Bugün"; others short weekday + day
   number ("Tue 30" / "Sal 30"). No month names, no emoji in the daily popup
   (weather type = the existing localised `lang::weather_description` text only).
7. `[assumed]` Temps shown as `"{min}° / {max}°"` (low / high, rounded).
8. `[assumed]` Daily fetch = one new `get_daily` HTTP call **each time the 7-day
   popup opens** (lazy, exactly like the graph's hourly fetch at forecast.rs:124-134),
   **not cached** — `get_hourly` already hits the network on every call; the only
   cache (`CacheEntry`, weather.rs:54-66) covers current weather only. Rejected
   alternative: merging hourly+daily into one request — fewer bytes but touches the
   hourly URL, `WM_FORECAST_RESULT` payload, the tooltip path and app state; not worth
   the seams.
9. `[assumed]` Settings field name `graph_text_bold` (JSON key), self-labelled toggle
   button row identical to the show-pill row (settings.rs:361-368), placed after it in
   the Appearance card.
10. `[assumed]` No new Cargo dependencies, no new `windows` crate features (everything
    used is already imported somewhere in src; `IDC_HAND` lives in the already-enabled
    `Win32_UI_WindowsAndMessaging`).

## 1. FEATURE A — Precipitation threshold colors

All in `src/ui/forecast.rs`.

- New constants next to the palette block (forecast.rs:40-46):

```rust
const PRECIP_BLUE: u32   = 0xFF_5A_A0_FF; // same RGB as today's bar (90,160,255), alpha 255
const PRECIP_YELLOW: u32 = 0xFF_FF_C1_07; // amber
const PRECIP_ORANGE: u32 = 0xFF_FF_8C_00; // dark orange
const PRECIP_RED: u32    = 0xFF_F4_43_36; // red 500
```

- New pure function (unit-tested; shared with the daily popup):

```rust
/// Threshold color for a precipitation percentage: <5 blue, 5-24 yellow,
/// 25-49 orange, >=50 red. Input clamped to 0..100.
pub fn precip_color(pct: i32) -> u32
```

- `draw_graph` bar loop (forecast.rs:382-392): replace
  `SolidBrush::new((((50 + pct) as u32) << 24) | (90 << 16) | (160 << 8) | 255)`
  with `SolidBrush::new(precip_color(pct))`. The `pct > 0` no-bar-at-zero gate and the
  `%` text label (still `PRECIP_TEXT`) are unchanged.

Regression test (forecast.rs tests): `precip_color` boundaries — 0/4 → blue,
5/24 → yellow, 25/49 → orange, 50/100 → red, `-5` → blue (clamp), `120` → red (clamp).

## 2. FEATURE B — "Graph text bold"

### 2.1 Config (`src/config.rs`)

- `Settings` (config.rs:24-49): new field `pub graph_text_bold: bool` (after
  `graph_h`).
- `Default` (config.rs:51-70): `graph_text_bold: false`.
- `sanitize` (config.rs:91): no change (bools are left alone — show_pill precedent).
- Container-level `#[serde(default)]` (config.rs:23) already fills a missing key from
  `Default` → old settings.json loads with `false`, zero migration. New serde ignores
  unknown keys, so an older binary still loads a newer settings.json (rollback-safe).

### 2.2 Forecast fonts (`src/ui/forecast.rs`)

- `Forecast::new` (forecast.rs:68-94): new parameter `bold: bool`, inserted after
  `weather_desc: &str`. Signature becomes
  `new(app_hwnd, owner_hwnd, city, weather_desc, bold, client, w, h)`.
- Fonts (forecast.rs:86-90): `font_label` (7.5), `font_status` (9.0), `font_precip`
  (7.0) take `if bold { gdip::STYLE_BOLD } else { gdip::STYLE_REGULAR }`.
  `font_header` stays `STYLE_BOLD` unconditionally.
- New struct field `down_in_btn: bool` (see §3.3), initialised `false`.

### 2.3 App pass-through (`src/app.rs`)

- `toggle_forecast` (app.rs:171-179): pass `self.cfg.graph_text_bold` as the new 5th
  argument.

### 2.4 Settings dialog (`src/ui/settings.rs`)

- `ID_GRAPH_BOLD: i32 = 1016` (after `ID_SHOW_PILL`, settings.rs:73).
- `Dialog` fields: `bold_sel: bool` (next to `show_pill_sel`, settings.rs:92).
- `build()` (after the show-pill row, settings.rs:361-369, before `card_bottom`):

```rust
y += ROW_H;
let bold_w = (controls::measure_text_at_dpi(
    self.font, lang::texts().lbl_graph_bold, (96.0 * self.scale) as u32,
) + 24).clamp(0, CLIENT_W - CTRL_X - M);
self.btn_at(ID_GRAPH_BOLD, lang::texts().lbl_graph_bold, CTRL_X, y, bold_w, 32);
let card_bottom = y + 32 + bottom_pad;   // was y + 32 + bottom_pad one row earlier
```

  Self-labelled toggle button — identical pattern to `ID_SHOW_PILL` (no `lbl()` call,
  so `label_hwnds` stays 8 entries).
- `CLIENT_H` 872 → **922** (settings.rs:59; one more ROW_H=50; tip/buttons flow from
  the running `y`, no other coordinate edits). Pre-existing note: the dialog already
  overflows 768p work areas at 770+; +50 keeps the same accepted failure class.
- `load_values` (settings.rs:416): `self.bold_sel = cfg.graph_text_bold;`
- `save()` (settings.rs:470/483): read `let bold = self.bold_sel;` with the other
  control reads; commit `cfg.graph_text_bold = bold;` next to `cfg.show_pill`.
- `WM_DRAWITEM` (settings.rs:710-717): add `ID_GRAPH_BOLD` to the Accent/Normal arm
  keyed on `self.bold_sel` (same as `ID_SHOW_PILL`).
- `WM_COMMAND` (settings.rs:778-783): `ID_GRAPH_BOLD => { self.bold_sel = !self.bold_sel; InvalidateRect(item(ID_GRAPH_BOLD)) }`.
- `relabel_controls` (settings.rs:508-521): add `(ID_GRAPH_BOLD, t.lbl_graph_bold)`
  to the button relabel list; generalize `resize_show_pill` (settings.rs:535-555) to
  `fn resize_self_labelled(&mut self, id: i32, text: &str)` and call it for both
  `ID_SHOW_PILL` and `ID_GRAPH_BOLD` (live language relabel keeps both fitting).

Activation: next popup open (popups are per-click constructions). A popup already open
while settings Save happens keeps its old fonts until reopened — same accepted model
as the language switch.

## 3. FEATURE C — 7-day forecast popup

### 3.1 Data layer (`src/weather.rs`)

- `const DAILY_COUNT: usize = 7;` next to `HOURLY_COUNT` (weather.rs:13).
- New struct after `HourlyEntry` (weather.rs:42):

```rust
/// One daily point (Open-Meteo `daily`, city-local dates from `daily.time`).
#[derive(Debug, Clone)]
pub struct DailyEntry {
    pub rd: i64,          // Rata Die of the date (datetime.rs Date::to_rd)
    pub code: i32,        // WMO weather code
    pub t_max: f64,       // °C
    pub t_min: f64,       // °C
    pub precip_pct: i32,  // % max probability; null parses as 0
}
```

- New pure parser (testable offline, mirrors the hourly parse style):

```rust
fn daily_from_json(root: &serde_json::Value) -> Vec<DailyEntry>
```

  Walks `daily.time` / `daily.weather_code` / `daily.temperature_2m_max` /
  `daily.temperature_2m_min` / `daily.precipitation_probability_max` as parallel
  arrays (same tolerant per-index `as_str`/`as_f64` pattern as `get_hourly`,
  weather.rs:241-274). Rules: missing `daily`/`time`/`weather_code` → empty vec;
  a day missing either temperature is **skipped** (broken row); `precipitation_probability_max`
  null → `0`; date `"yyyy-MM-dd"` → `Date::new(y,mo,da).to_rd()`; capped at
  `DAILY_COUNT`.

- New fetch (network twin of `get_hourly`, weather.rs:217):

```rust
/// Next 7 city-local days: weather code, min/max temperature, max precip probability.
pub fn get_daily(&self, city: &str) -> Vec<DailyEntry>
```

  `resolve_city` → URL (verified above) → `net::get_string` →
  `serde_json::from_str::<Value>` → `daily_from_json`. Any failure → empty vec. No
  cache write (hourly precedent). `get_hourly` itself is untouched.

### 3.2 Messages

- `src/ui/forecast.rs`: `pub const WM_DAILY_OPEN: u32 = WM_APP + 16;` (forecast posts
  it, app handles — same home rule as `WM_GRAPH_SIZE`). **`WM_APP + 13` is taken**
  (`WM_WIDGET_FULLSCREEN`, widget.rs:37); +11/+12 taken (forecast.rs:29-31).
- `src/ui/daily.rs`: `pub const WM_DAILY_RESULT: u32 = WM_APP + 14;` (worker → app,
  `Box<Vec<DailyEntry>>` in lparam) and `pub const WM_DAILY_CLOSED: u32 = WM_APP + 15;`
  (daily window → app on user close).

### 3.3 Button inside the graph (`src/ui/forecast.rs`)

- Constants: `const DAILY_BTN_W: i32 = 64; const DAILY_BTN_H: i32 = 20;`
- Geometry helpers next to `in_grip` (forecast.rs:172-176):

```rust
fn daily_btn_rect(&self) -> (f32, f32, f32, f32)  // (cw - 64 - 8, 4, 64, 20)
fn in_daily_btn(&self, x: f32, y: f32) -> bool
```

- Draw (in `draw_graph`, right after the header block, forecast.rs:304-310):
  settings-card double fill (border then inset, controls.rs card pattern): outer
  `fill_rounded` with `AXIS`, inner 1px-inset `fill_rounded` with `GRID`, radius 4-5;
  centered text `lang::texts().btn_7day` in `font_label` with a local
  `StringFormat::new(gdip::ALIGN_CENTER, gdip::ALIGN_CENTER)` (header_fmt precedent).
  Only drawn when `hours` is non-empty (empty state keeps the full-window status).
- Header rect narrowed so text can never run under the button:
  `rectf(plot_l, 5.0, plot_w - DAILY_BTN_W as f32 - 10.0, 20.0)`.
  "°C" label moves left of the button: `rectf(cw - DAILY_BTN_W as f32 - 10.0 - uw, 6.0, uw + 2.0, uh)`.
- `WM_LBUTTONDOWN` (forecast.rs:429-440): add
  `self.down_in_btn = !self.hours.is_empty() && self.in_daily_btn(x as f32, y as f32);`
  (grip logic unchanged — resizing still works in the empty state as today).
- `WM_LBUTTONUP` (forecast.rs:441-447) becomes:

```rust
let (x, y) = /* extracted from lparam as today */;
let was_grip = self.down_in_grip;
let was_btn = self.down_in_btn;
self.down_in_grip = false;
self.down_in_btn = false;
if was_grip {
    // resize drag ended — existing no-close behavior
} else if was_btn && self.in_daily_btn(x as f32, y as f32) {
    PostMessageW(Some(self.app_hwnd), WM_DAILY_OPEN, WPARAM(0), LPARAM(0));
} else {
    self.close_graph();
}
```

  Press on the button + release outside → falls through to `close_graph` (standard
  button cancel semantics).
- `WM_SETCURSOR` (forecast.rs:448-464): three-way cursor — grip → `IDC_SIZENWSE`,
  daily button (only when hours non-empty) → `IDC_HAND`, else `IDC_ARROW`
  (`LoadCursorW(None, IDC_HAND).unwrap_or_default()` — same defensive shape).

Landing order note: once this task lands but before the daily window exists,
clicking the button posts `WM_DAILY_OPEN`, which `App::message` ignores (`_ => None`)
— a visible, inert, harmless intermediate state.

### 3.4 The popup window (`src/ui/daily.rs`, new file; `pub mod daily;` in ui/mod.rs)

Mirror of forecast.rs structure (same imports, same layered-popup mechanics):

```rust
pub const DEFAULT_W: i32 = 500;
pub const DEFAULT_H: i32 = 260;

pub struct Daily {
    pub hwnd: HWND,
    app_hwnd: HWND,
    city: String,
    days: Vec<DailyEntry>,
    status: String,               // reuses lang loading_forecast / no_forecast
    font_header: Font,            // Segoe UI 9.0 STYLE_BOLD
    font_row: Font,               // Segoe UI 8.0, STYLE_BOLD iff bold param
    fmt: StringFormat,            // near/near
    fmt_far: StringFormat,        // far/near (right-aligned columns)
    buffer: Option<Bitmap>,
    measure_bmp: Bitmap,
}

impl Daily {
    pub fn new(app_hwnd: HWND, anchor_hwnd: HWND, city: &str, bold: bool,
               client: Arc<Client>) -> Box<Self>;
    pub fn alive(&self) -> bool;
    pub fn set_days(&mut self, days: Vec<DailyEntry>);   // empty -> no_forecast status
    pub fn close(&mut self);                              // posts WM_DAILY_CLOSED, DestroyWindow
    fn place_above_anchor(&self, w: i32, h: i32) -> (i32, i32);  // copy of place_above_owner
    fn render_frame(&mut self); fn paint(&mut self); fn invalidate(&self);
    fn draw_rows(&self, g: &Graphics);
}
```

- Window: class `w!("WeatherPillDaily")`, empty title,
  `WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`, `WS_POPUP`,
  `SetLayeredWindowAttributes(.., 242, LWA_ALPHA)` (same 0.95 opacity),
  `ShowWindow(SW_SHOW)` + `SetForegroundWindow`, then `render_frame()`.
  No grip, no `WM_GETMINMAXINFO` (not resizable). Fixed size `DEFAULT_W × DEFAULT_H`
  raw px — same px convention as the graph's default 480×240.
- Positioning `place_above_anchor`: identical formula to forecast.rs:154-170 with the
  graph window as anchor; invalid anchor → bottom-right of the primary work area.
- Deferred fetch in `new` (mirror forecast.rs:121-134): spawn thread →
  `client.get_daily(&city)` → `PostMessageW(app_hwnd, WM_DAILY_RESULT, 0,
  Box::into_raw(Box::new(days)))`. No `catch_unwind` — same risk profile as the
  existing hourly spawn.
- Render layout (client 500×260):
  - Header: `format!("{} — {}", lang::texts().daily_title, self.city)` at
    `(14, 6, 472, 20)`, `font_header`, `LABEL_COLOR`, near/center.
  - Separator: `GRID` pen line y=30, x 14→486.
  - Rows i in 0..days.len(), `row_top = 36 + i * 30`:
    - Day label `(14, row_top+8, 110, 16)` near: row 0 → `lang::texts().today`;
      else `format!("{} {}", weekday_short, Date::from_rd(rd).day)` where
      `weekday_short` maps `Date::from_rd(rd).weekday()` (0=Sun..6=Sat, datetime.rs:44)
      through `[day_sun, day_mon, day_tue, day_wed, day_thu, day_fri, day_sat]`.
      `LABEL_COLOR`.
    - Description `(128, row_top+8, 220, 16)` near:
      `lang::weather_description(code)` (already localised), `0xFFFFFFFF`.
    - Temps `(280, row_top+8, 116, 16)` **far**: `format!("{:.0}° / {:.0}°", t_min, t_max)`,
      `0xFFFFFFFF`.
    - Precip `(400, row_top+8, 86, 16)` **far**: `format!("{}%", precip_pct)`,
      `SolidBrush::new(forecast::precip_color(precip_pct))` — same thresholds as the
      graph bars (ties feature A and C together).
    - Hairline `GRID` separator at `row_top + 29`.
  - Empty state: centered `status` with `font_row` (copy of forecast.rs:224-243).
- `WindowHandler` arms: `WM_ERASEBKGND → 1`, `WM_PAINT → blit buffer`,
  `WM_KEYDOWN` Esc → `close()`, `WM_LBUTTONUP → close()` (any click closes),
  `WM_CLOSE → close()`, `WM_SIZE → render_frame + invalidate` (defensive).
- `Drop`: `DestroyWindow` if still alive (forecast.rs:475-483 copy).

### 3.5 App wiring (`src/app.rs`)

- Field `daily: Option<Box<Daily>>` (after `forecast`, app.rs:69); init `None`.
- Imports: `crate::ui::daily::{Daily, WM_DAILY_CLOSED, WM_DAILY_RESULT}`, add
  `WM_DAILY_OPEN` to the existing forecast import, add `DailyEntry` to the weather
  import.
- New method:

```rust
/// 7-day popup toggle: opened from the graph's "7 days" button. Guarded while
/// settings are open (the nested settings loop still dispatches popup clicks).
fn open_daily(&mut self) {
    if self.settings_open { return; }
    if let Some(d) = &mut self.daily {
        if d.alive() { d.close(); return; }   // toggle close; WM_DAILY_CLOSED clears the field
        self.daily = None;
    }
    let anchor = self.forecast.as_ref().filter(|f| f.alive()).map(|f| f.hwnd)
        .or_else(|| self.widget.as_ref().map(|w| w.hwnd))
        .unwrap_or_default();
    self.daily = Some(Daily::new(self.hwnd, anchor, &self.cfg.city,
        self.cfg.graph_text_bold, self.client.clone()));
}
```

  (`Daily::new` takes its size from `DEFAULT_W/DEFAULT_H` internally.)
- New message arms (mirror `WM_FORECAST_RESULT`, app.rs:512-521):

```rust
WM_DAILY_OPEN   => { self.open_daily(); }
WM_DAILY_RESULT => { let days = Box::from_raw(lparam.0 as *mut Vec<DailyEntry>);
                     if let Some(d) = &mut self.daily { if d.alive() { d.set_days(*days); } } }
WM_DAILY_CLOSED => { self.daily = None; }
```

- Every graph-close site also drops the daily window (`self.daily = None;` — Drop
  destroys the window; direct assignment, no extra message):
  `WM_GRAPH_SIZE` arm (app.rs:522-532), `CMD_TOGGLE_PILL` pill-off branch
  (app.rs:382-396), `WM_WIDGET_FULLSCREEN` arm (app.rs:559-569), `exit()`
  (app.rs:448-461). This enforces invariant "daily lifetime ⊆ graph lifetime".
- `toggle_forecast`: no change beyond the `bold` argument (§2.3).

## 4. LANGUAGE STRINGS (`src/lang.rs`)

11 new `Texts` fields, EN + TR (struct compile-enforces both tables are complete):

| Field | English | Turkish | Where used / fit |
|---|---|---|---|
| `lbl_graph_bold` | Graph text bold | Grafik metni kalın | settings toggle (measured width, fits CTRL_W clamp) |
| `btn_7day` | 7 days | 7 gün | graph button, 64×20 at 7.5pt (~30 px) fits |
| `daily_title` | 7-Day Forecast | 7 Günlük Tahmin | daily popup header at 9pt bold, fits 472 px |
| `today` | Today | Bugün | daily row 0 |
| `day_mon` | Mon | Pzt | daily rows |
| `day_tue` | Tue | Sal | |
| `day_wed` | Wed | Çar | |
| `day_thu` | Thu | Per | |
| `day_fri` | Fri | Cum | |
| `day_sat` | Sat | Cmt | |
| `day_sun` | Sun | Paz | |

- Reused (no new strings): daily popup loading/error states use existing
  `loading_forecast` / `no_forecast`; weather types use existing
  `lang::weather_description`.
- Extend `tr_fields_are_non_empty` (lang.rs:297-345) with the 11 new fields; add a
  test asserting the new fields are non-empty in **both** EN and TR.
- All TR chars (Ç, ü, ı) are Latin-1/Ext-A, already proven on every UTF-16 display
  path (gdip draw_string encode_utf16, forecast.rs:487-498 test).

## 5. INVARIANTS

1. **Payload freed exactly once**: every `WM_DAILY_RESULT` lparam is
   `Box::from_raw`'d in the app handler regardless of window state (mirror of
   `WM_FORECAST_RESULT`, app.rs:512-521). No leak, no double-free.
2. **Daily lifetime ⊆ graph lifetime**: all four graph-close sites clear
   `App.daily` (§3.5). A stray `WM_DAILY_CLOSED` afterwards is idempotent
   (`self.daily = None` again).
3. **Message ordering makes toggles safe**: posted messages are queued in click
   order, so a `WM_DAILY_CLOSED`/`WM_GRAPH_SIZE` from an earlier click is always
   processed before the next click's message (same property the existing
   graph toggle relies on).
4. **Close-on-any-click preserved**: the graph still closes on any click outside the
   grip and the 7-day button; the daily popup closes on any click. The button only
   fires on press+release inside its rect (`down_in_btn` + release re-check), and only
   when the graph has data (button not drawn in the empty state).
5. **Precip color is a pure function of pct** with clamped input — one implementation
   shared by graph bars and daily rows; locked by a boundary unit test.
6. **Settings compatibility both ways**: container `#[serde(default)]` (config.rs:23)
   → old files load with `graph_text_bold == false`; serde ignores unknown keys →
   older binaries load newer files. Locked by config tests.
7. **Lang table exhaustiveness**: `Texts` struct + complete `EN`/`TR` consts
   (compile-enforced) + extended non-empty test.
8. **No new crates / features**: Cargo.toml unchanged (gate check).
9. **Zombie-window safety**: `Daily::Drop` destroys the window if alive; `alive()`
   guards every app→window call (forecast pattern).

## 6. LOGIC — states and sequences

Forecast popup states (unchanged model, one new transition): `empty/loading → data`
on `WM_FORECAST_RESULT`; `data → (destroyed)` on close paths; NEW: `data → (app
spawns Daily)` on button click — the forecast itself never leaves the `data` state on
button click.

Daily popup states:
- `(none)` — `App.daily == None`.
- `opening`: window alive, `days` empty, status "Loading forecast..."/"Tahmin
  yükleniyor...". Trigger: `WM_DAILY_OPEN` with no live daily. Guard: not
  `settings_open`.
- `data`: `WM_DAILY_RESULT` arrived with ≥1 entry. Render 7 rows.
- `error`: `WM_DAILY_RESULT` arrived empty (network/parse/city failure) → status
  "No forecast available"/"Tahmin yok". Stays until closed; reopening re-fetches.
- `(none)` again: any click inside / Esc / `WM_CLOSE` → `close()` posts
  `WM_DAILY_CLOSED` → app clears the field; or any graph-close site clears it
  directly.

Sequence 1 (happy path): click pill → graph `opening` → bars colored by threshold →
click "7 days" (press+release inside rect) → `WM_DAILY_OPEN` → daily `opening`
positioned above the graph → `WM_DAILY_RESULT` → 7 rows (Today, then Tue 30 …, desc,
"5° / 11°", colored %). Click daily body → daily destroyed, graph untouched. Click
graph body → `close_graph` → `WM_GRAPH_SIZE` → app clears forecast AND daily.

Sequence 2 (adverse — stuck fetch): open daily, network hangs → daily stays
`opening`. Click daily → closes; the late `WM_DAILY_RESULT` is still freed by
`Box::from_raw` (invariant 1) and dropped on the floor (`daily` is None). Click the
button again → fresh fetch attempt. No stuck state, no leak.

Sequence 3 (adverse — rapid toggle): button click ×2 fast → first `WM_DAILY_OPEN`
creates, second sees `alive()` → `close()` posts `WM_DAILY_CLOSED` and returns; the
posted close is processed before any third click (invariant 3). Third click reopens.
Never two daily windows.

Sequence 4 (adverse — settings mid-flight): settings opens while graph+daily are
open (tray menu → Settings). Button click posts `WM_DAILY_OPEN`, `open_daily` returns
early (`settings_open` guard) → no-op. Graph/daily remain until their own close
paths.

Sequence 5 (feature B adverse): settings.json from v0.1.6 (no `graph_text_bold`
key) → loads `false` → graph renders regular fonts; toggle+Save writes `true` → next
open bold. Rollback to an older binary: unknown key ignored, everything else works.

No sequence contradicts the spec.

## 7. FAILURE AND CONTINUITY

- **get_daily network/parse failure** → empty vec → daily popup shows the localised
  "No forecast available" status; user closes and retries. No cache poisoning (no
  cache involved), no app state left behind (`WM_DAILY_CLOSED`/direct None).
- **Daily worker panics** → thread dies, no message posted → popup stuck at
  "Loading forecast..." until the user closes it. Identical risk profile to the
  existing hourly spawn (forecast.rs:124-134) — accepted, documented.
- **Worker outlives the window** → `WM_DAILY_RESULT` handler frees the Box and
  skips the paint (invariant 1).
- **Half-written settings.json** → existing `write_atomic` (config.rs:140) +
  `load_from` corrupt-file fallback to defaults (config.rs:127-136) — unchanged.
- **Migration**: none needed — additive serde field with container default; new key
  simply appears in the next `save()`. Rollback: forward-compatible (unknown keys
  ignored).
- **Window DPI**: daily popup uses the graph's raw-px convention (fonts are pt-unit
  GDI+ on a 96-DPI bitmap — identical rendering characteristics to the graph popup).
  At high DPI the popup is proportionally smaller on screen than the (user-resized)
  graph — accepted; the graph's own default 480×240 behaves the same way today.

## 8. NOT DOING (rejected as over-engineering)

- No merging of hourly+daily into one request (assumption 8 — seams outweigh bytes).
- No caching of daily data; no cache-format change of any kind.
- No emoji/icons in the daily popup (text descriptions only; GDI+ emoji fallback in
  the popup is unproven, the pill's emoji font path is widget-specific).
- No month names in day labels; no mini precip bars per day (colored % only).
- No resizing/position persistence for the daily popup; no drag/move for either popup.
- No hover highlight on the 7-day button (cursor change only — the graph popup has
  no hover tracking today; the grip sets the same precedent).
- No bold toggle for the pill/settings dialog text (graph-family surfaces only).
- No theme integration for the popups (they keep the fixed dark palette,
  forecast.rs:39-46).
- No new crates, no new windows features, no new lang machinery.

## 9. DECOMPOSITION (one task per file; parallel waves)

Seams are fixed above; coders fill them in.

- **T1 `src/config.rs`** — add `graph_text_bold` (+Default false), tests
  (missing-key → false; true/false round-trip; extend the legacy fixture test).
  Parallel with T2/T3. Out of scope: everything else.
- **T2 `src/lang.rs`** — 11 fields × EN/TR (§4 table), extend non-empty test, add
  both-language test. Parallel with T1/T3. Out of scope: call sites.
- **T3 `src/weather.rs`** — `DAILY_COUNT`, `DailyEntry`, `daily_from_json`,
  `get_daily`, canned-payload tests (§3.1; use the verified live response JSON as the
  fixture). Parallel with T1/T2. Out of scope: any UI.
- **T4 `src/ui/settings.rs`** — bold toggle row (§2.4). Needs T2 (string). Parallel
  with T5 (disjoint files). Out of scope: forecast/app.
- **T5 `src/ui/forecast.rs`** — precip colors + `precip_color` + button (geometry,
  draw, hit-test, cursor) + `WM_DAILY_OPEN` + `bold` param/fonts + threshold test
  (§1, §2.2, §3.2, §3.3). Needs T2. Parallel with T4. Out of scope: daily.rs, app.rs.
- **T6a `src/app.rs` (minimal)** — pass `self.cfg.graph_text_bold` into
  `Forecast::new` (§2.3). Needs T5 (new signature). Parallel with T6b (disjoint).
  Out of scope: daily wiring.
- **T6b `src/ui/daily.rs` + `src/ui/mod.rs`** — the whole daily popup (§3.4) +
  row-label/weekday test. Needs T2, T3, T5 (`precip_color`). Parallel with T6a.
  Out of scope: app.rs.
- **T7 `src/app.rs` (daily wiring)** — `daily` field, `open_daily`, three message
  arms, four graph-close sites, imports (§3.5). Needs T6a (same file → strictly
  serial after it) and T6b. Final task; must leave the tree green.

Serial constraints: T6a before T7 (same file); T6b before T7 (types); everything
else is parallelizable by wave as above.

## 10. WHAT WOULD CHANGE THIS PLAN

1. **`precipitation_probability_max` unavailable/null for the user's cities** (it is
   documented as not guaranteed for all models/regions). Cheap to learn now: fetch
   the daily URL for 2-3 target cities and check for nulls. Nulls already parse as
   0%, so only widespread absence would force a different variable (e.g. `precipitation_sum`).
2. **User rejects the drawn-button UX** (wants a "real" button / different
   placement). Localized to forecast.rs §3.3 only; nothing downstream moves.
3. **User wants the 7-day popup resizable or its size remembered** — adds config
   fields + a grip port + `WM_GRAPH_SIZE`-style persistence; a moderate rework of
   §3.4 only.
