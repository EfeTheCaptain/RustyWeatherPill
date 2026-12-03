# SPEC — Turkish language support for RustyWeatherPill

Baseline: HEAD `15aae20`, 24 tests passing, `cargo check --all-targets` warning-free.
Goal: every user-visible string renderable in Turkish or English, picked from a control
in the existing settings dialog, persisted across restarts. Nothing else changes.

## ASSUMPTIONS (reject in one pass if wrong)

- `[assumed]` "Full" = every string the user can see. No locale-formatted numbers/dates
  beyond what exists ("{}°C", "{}%", "HH:mm" stay — Turkish uses the same forms).
- `[assumed]` Product names stay untranslated: tray tooltip "RustyWeatherPill"
  (app.rs:117), MessageBox title "WeatherPill" (settings.rs:390), window class names.
- `[assumed]` English remains the fallback for any string not in the table (there are
  none by design — the table is exhaustive over the inventory below).
- `[decided]` Language values Auto/English/Turkish; default Auto (reads Windows UI
  language). Matches the existing theme "Auto" precedent; Turkish-Windows users get
  Turkish with zero clicks, everyone else English.

## 1. LANGUAGE MODEL

- Persisted field: `language: String` in `Settings` (src\config.rs:24).
- Allowed values: `"Auto"` | `"English"` | `"Turkish"`. Default: `"Auto"`.
- Sanitize (config.rs:85): `if !matches!(self.language.as_str(), "Auto"|"English"|"Turkish") { self.language = "Auto".into(); }` — same exact-match style as `ui_size`.
- `#[serde(default)]` on the struct (config.rs:23) already covers a missing key, so an
  old 0.1.4 settings.json loads with `language == "Auto"` with zero migration code.
- Auto resolution (startup + on each settings Save, nowhere else):
  `GetUserDefaultUILanguage()` (Win32_Globalization; one feature line in Cargo.toml),
  Turkish when `(langid & 0x3FF) == 0x1F` (LANG_TURKISH; tr-TR = 0x041F).
  No WM_SETTINGCHANGE tracking: Windows display-language changes require re-login;
  re-resolving on every settings Save is enough.

## 2. LOOKUP MECHANISM

New file `src\lang.rs` (~230 lines incl. tests). A hand-written static table: two
structs of `&'static str`, one lookup function. No trait, no registry, no macro,
no catalog file, no builder.

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang { En, Tr }

/// Returns the currently active language (En or Tr). Used by call sites that
/// need branching logic instead of a format string (e.g. tooltip in app.rs).
pub fn active() -> Lang;

/// Every user-visible string, keyed by call site. Copy: all fields are &'static str,
/// so a surface can snapshot it once at build time (`let t = lang::texts();`).
#[derive(Clone, Copy)]
pub struct Texts {
    pub loading: &'static str,          // pill "Loading..." (app.rs:86, widget.rs:158)
    pub err: &'static str,              // pill error "Err" (weather.rs ERR_TEXT use in app)
    pub loading_forecast: &'static str, // forecast.rs:83
    pub no_forecast: &'static str,      // forecast.rs:145
    pub next_12_hours: &'static str,    // forecast.rs:299 header prefix
    pub menu_force_update: &'static str,// app.rs:310
    pub menu_clear_cache: &'static str, // app.rs:311
    pub menu_settings: &'static str,    // app.rs:312
    pub menu_exit: &'static str,        // app.rs:313
    pub tooltip_precip: &'static str,   // English "% precip" word (kept for the EN format)
    /// Tooltip format with 3 holes (desc, temp, precip). EN: "{} {}°C, {}% precip"
    /// TR: "{} {}°C, %{} yağış". DOCUMENTATION ONLY — the runtime format is
    /// selected by `match lang::active() { Lang::Tr => format!("{} {}°C, %{} yağış", ...), Lang::En => format!("{} {}°C, {}% precip", ...) }`
    /// in app.rs. This field remains for reference and tests.
    pub tooltip_fmt: &'static str,
    pub sec_location: &'static str,     // settings.rs:533 "LOCATION"
    pub sec_position: &'static str,     // "WIDGET POSITION"
    pub sec_appearance: &'static str,   // "APPEARANCE"
    pub lbl_city: &'static str,         // settings.rs:282
    pub lbl_offset_x: &'static str,     // settings.rs:295
    pub lbl_offset_y: &'static str,     // settings.rs:300
    pub lbl_font_family: &'static str,  // settings.rs:312
    pub lbl_font_size: &'static str,    // settings.rs:321
    pub lbl_graph_scale: &'static str,  // settings.rs:326
    pub lbl_ui_size: &'static str,      // settings.rs:335
    pub lbl_language: &'static str,     // NEW row
    pub combo_auto: &'static str,       // "Auto"
    pub combo_english: &'static str,    // "English"
    pub combo_turkish: &'static str,    // "Turkish"
    pub small: &'static str, pub medium: &'static str, pub large: &'static str, // settings.rs:338-340
    pub cancel: &'static str,           // settings.rs:356
    pub save: &'static str,             // settings.rs:357 "Save changes"
    pub tip: &'static str,              // settings.rs:554
    pub city_required: &'static str,    // settings.rs:390
    pub wd_unknown: &'static str,       // weather.rs:374
    // + one field per weather_description arm (17 total): wd_clear, wd_mainly_clear,
    //   wd_partly_cloudy, wd_overcast, wd_fog, wd_drizzle, wd_freezing_drizzle,
    //   wd_rain, wd_freezing_rain, wd_snow, wd_snow_grains, wd_rain_showers,
    //   wd_snow_showers, wd_thunder, wd_thunder_hail
}

pub const EN: Texts = Texts { /* current English strings verbatim */ };
pub const TR: Texts = Texts { /* Turkish */ };

pub fn texts() -> &'static Texts;

/// Localised `weather_description` port (weather.rs:357). Turkish set:
/// Clear=Açık, Mainly clear=Az bulutlu, Partly cloudy=Parçalı bulutlu,
/// Overcast=Kapalı, Fog=Sis, Drizzle=Çisenti, Freezing drizzle=Dondurucu çisenti,
/// Rain=Yağmur, Freezing rain=Dondurucu yağmur, Snow=Kar, Snow grains=Kar taneleri,
/// Rain showers=Sağanak yağmur, Snow showers=Sağanak kar,
/// Thunderstorm=Gök gürültülü fırtına, Thunderstorm with hail=Dolu fırtınası,
/// Unknown=Bilinmiyor
pub fn texts() -> &'static Texts;

/// Localised weather description dispatch (UI callers only).
pub fn weather_description(code: i32) -> &'static str;
```

`texts()` reads a global set at startup — copied from the proven `theme::STYLE`
mutex pattern (theme.rs:130). `active()` reads the same global.

```rust
static LANG: Mutex<Lang> = Mutex::new(Lang::En);
pub fn set(l: Lang) { *LANG.lock().unwrap() = l; }
pub fn texts() -> &'static Texts { match *LANG.lock().unwrap() { Lang::Tr => &TR, Lang::En => &EN } }
pub fn active() -> Lang { *LANG.lock().unwrap() }
```

Read once into a global, NOT passed down. Reasons: (1) identical shape to
`theme::current()` every UI file already calls; (2) the dialog would otherwise need
a new `SettingsHost` method or a field threaded through `Dialog`, both bigger diffs;
(3) forecast/widget draw code is deep call stacks from paint handlers with no config
access. `Lang` is `Copy` and the mutex is uncontended (UI thread only).

Note on where the description table lives: `weather::weather_description`
(weather.rs:357) keeps its English `match` unchanged (still unit-tested). The UI
callers (app.rs:158, app.rs:278 and the forecast header path) switch to
`lang::weather_description(code)`, which returns TR strings when Lang::Tr and
delegates to `weather::weather_description` otherwise. One dispatch point, no
duplicate English table, no change to the tested function.

## 3. PERSISTENCE CONTRACT

- Field: `language` (exact name), JSON `"Auto"|"English"|"Turkish"`.
- Module registration: `pub mod lang;` in src/lib.rs (not cfg-gated).
- Config: `language` field in `Settings` (config.rs:24 struct), `#[serde(default)]` at :23, Default "Auto" in `impl Default` (config.rs:47). Sanitize (config.rs:85) clamps non-`Auto|English|Turkish` to "Auto". Legacy test proves missing key => "Auto".
- Cargo.toml: `"Win32_Globalization"` feature enabled for `GetUserDefaultUILanguage()`.
- Save: existing `Settings::save()` path — settings.rs save() already clones cfg and
  calls `.save()` (settings.rs:437). Add `cfg.language = <combo selection>;` next to
  `cfg.ui_size = ...` (settings.rs:424).
- Load: `#[serde(default)]` gives "Auto" for files without the key. sanitize()
  clamps garbage ("turkish", "", "Klingon") to "Auto".
- Dialog open: read via the existing `self.host().cfg()` (settings.rs:361 pattern);
  selection index = position in `["Auto","English","Turkish"]` case-insensitive,
  `.unwrap_or(0)` — same shape as `ui_i` (settings.rs:378-382).
- After Save returns to app.rs `run_settings` (app.rs:382): re-resolve Auto and call
  `lang::set()` before `apply_config()`. One line each inside the existing `Ok` arm.

## 4. DIALOG LAYOUT DELTA

New combobox `ID_LANGUAGE: i32 = 1014` after the settings.rs:313 ID block.
Placement: a new row inside the Appearance card, after the "Interface size" button
row (settings.rs:340), before `card_bottom` is computed (settings.rs:341):

```rust
y += ROW_H;  // wait: Interface size row does NOT advance y; see below
```

Correction — precise: at settings.rs:335-341 the Interface size row sets
`card_bottom = y + 32 + bottom_pad` WITHOUT advancing y. The new row inserts as:

```rust
self.lbl(t.lbl_language, inner_left, y + ROW_H, LABEL_W, false);
let lang = self.combo_at(ID_LANGUAGE, inner_right - SMALL_W, y + ROW_H, SMALL_W);
controls::combo_add(lang, t.combo_auto);
controls::combo_add(lang, t.combo_english);
controls::combo_add(lang, t.combo_turkish);
let card_bottom = y + ROW_H + CTRL_H + bottom_pad;   // was y + 32 + bottom_pad
```

(i.e. the row occupies `y + ROW_H` and card_bottom moves from `y+32+bottom_pad` to
`y+ROW_H+CTRL_H+bottom_pad`, a +52 logical px growth.)

- `CLIENT_H: i32 = 770` -> `822` (settings.rs:54). Everything below (tip_rect, Save/
  Cancel buttons) flows from the same running `y`, so no other coordinate changes.
- `s()` scales every coordinate by monitor DPI (settings.rs:208), so 100/125/150% all
  grow proportionally; the dialog is centered against the work area
  (place_window, settings.rs:212), 822 logical px still fits 768-logical-px-tall work
  areas? Check: 768p work area ~ 728 px < 822. This is PRE-EXISTING at 770
  (770 > 728 too) — the dialog already overflows 768p screens and clamps y to
  work.top (settings.rs:233 `y.max(work.top)`). The +52 delta does not create a new
  failure class. Accepted; no redesign.
- Widths: all labels use LABEL_W=176. Longest Turkish label is
  "Interface size" -> "Arayüz boyutu" (13 chars < 14) and "Font family" ->
  "Yazı tipi ailesi" (16 chars, ~117 px at 14 pt Segoe UI < 176). "Horizontal
  offset" -> "Yatay konum" (shorter). "Save changes" -> "Değişiklikleri kaydet"
  (21 chars ≈ 150 px at 14 pt) fits BTN_W=128? 21 chars × ~7 px = 147 > 128 — WILL
  CLIP. Mitigation (minimal): Turkish save text "Kaydet" (6 chars). Turkish is
  allowed to be terser than a literal translation; the mitigation is choosing short
  Turkish strings, not widening buttons. Verified each below in §6.
- The combobox item texts "Otomatik"/"İngilizce"/"Türkçe" fit SMALL_W=120 (max 9
  chars ≈ 63 px) — no clipping.

## 5. ACTIVATION BEHAVIOUR

Chosen: (a) takes effect next time each surface is (re)built, driven by the global
`LANG` set during `run_settings`'s Ok arm — with two confirmed-by-read properties:

1. The tray menu is rebuilt per right-click (app.rs:298-350 `show_menu` constructs
   AppendMenuW calls with literals each time) — a language change is picked up on
   the next right-click with zero extra code. VERIFIED in source.
2. The forecast popup is constructed per click (`toggle_forecast` -> `Forecast::new`,
   app.rs:145-169; literals at forecast.rs:83 "Loading forecast..." and :145
   "No forecast available" and :299 header) — next open is Turkish. VERIFIED.
3. The settings dialog rebuilds per open (`settings::run` -> `Dialog::build` with
   literals) — but the language row must show in the CURRENT language while open.
   Since Save closes the dialog (finish -> DestroyWindow, settings.rs:460-467),
   the reopen is automatic. VERIFIED.
4. The pill: `set_weather` re-renders on the next weather result. The transient
   "Loading..."/error text lives in App.text/Widget.text and is only re-sent on a
   weather event. A mid-session language switch leaves a stale English "Loading..."
   only until the next weather tick (≤5 min). Accepted as not user-hostile: the pill
   normally shows temperature+emoji, which is not language.
5. Tray tooltip: rebuilt on every successful weather result (`sync_tray_tooltip`,
   app.rs:274) — picks up on the next refresh. VERIFIED.

Mid-session change while the forecast popup is OPEN: the popup is already drawn to
its own buffer; it keeps showing English until closed and reopened. The dialog Save
handler can only run while settings is open, and `toggle_forecast` returns early
when `settings_open` (app.rs:146-148), so the popup cannot be opened during the
change. No forced redraw of an open popup. This is the laziest correct option.

## 6. STRING TABLE (Turkish values chosen for fit)

| Key | English | Turkish | Fit note |
|---|---|---|---|
| loading | Loading... | Yükleniyor... | pill, content-fit width — auto-resizes (widget.rs:282 resize_to_content measures, no fixed width) |
| err | Err | Hata | same |
| loading_forecast | Loading forecast... | Tahmin yükleniyor... | centered, measured (forecast.rs:219) |
| no_forecast | No forecast available | Tahmin yok | same |
| next_12_hours | Next 12 hours | Sonraki 12 saat | header, DrawString left-aligned in plot width — no clip risk |
| menu_force_update | Force Update | Şimdi Güncelle | menu, shell-measured — no clip |
| menu_clear_cache | Clear Cache | Önbelleği Temizle | menu |
| menu_settings | Settings | Ayarlar | menu |
| menu_exit | Exit | Çıkış | menu |
| tooltip_fmt | {} {}°C, {}% precip | {} {}°C, %{} yağış | tooltip format string; TR moves % before the number (Turkish convention), hence a format field not a word swap |
| sec_location | LOCATION | KONUM | DrawTextW DT_NOCLIP (settings.rs:549) — cannot clip |
| sec_position | WIDGET POSITION | PİL KONUMU | same |
| sec_appearance | APPEARANCE | GÖRÜNÜM | same |
| lbl_city | City | Şehir | LABEL_W=176, fits |
| lbl_offset_x | Horizontal offset | Yatay konum | fits |
| lbl_offset_y | Vertical offset | Dikey konum | fits |
| lbl_font_family | Font family | Yazı tipi | fits |
| lbl_font_size | Font size (pt) | Yazı boyutu (pt) | fits |
| lbl_graph_scale | Graph scale | Grafik ölçeği | fits |
| lbl_ui_size | Interface size | Arayüz boyutu | fits |
| lbl_language | Language | Dil | NEW row |
| combo_auto | Auto | Otomatik | SMALL_W=120 |
| combo_english | English | İngilizce | fits |
| combo_turkish | Turkish | Türkçe | fits |
| small/medium/large | Small/Medium/Large | Küçük/Orta/Büyük | BTN bw=88 (3×~6 chars ≈ 42 px) fits |
| cancel | Cancel | İptal | BTN_W=128 fits |
| save | Save changes | Kaydet | BTN_W=128 with ~20 px button padding leaves ~108 px; "Değişiklikleri kaydet" (21 chars, ~145 px at 14 pt) would clip, so the Turkish value is deliberately terser. Short string beats widening the button |
| tip | Tip: Drag the pill to reposition it. Left-click opens the forecast. | İpucu: Pili sürükleyerek taşıyın. Sol tık tahmini açar. | DT_WORDBREAK, rect 32 logical px tall = 2 lines; Turkish ~68 chars at 10 pt ≈ 2 lines (EN is 71 chars, also 2 lines) — same wrap count |
| city_required | City is required. | Şehir gerekli. | MessageBox, shell-sized |
| weather 15 arms | see §2 | see §2 | tooltip/popup, measured |

Turkish-specific chars: ğ ü ş ı İ Ö Ç — all Latin-1 Supplement + Latin Extended-A,
fully covered by Segoe UI and by UTF-16 (no surrogate pairs).

## 7. CALL-SITE CHANGES (exhaustive)

- app.rs:86 `text: "Loading...".into()` -> `lang::texts().loading.into()`
- app.rs:245 `self.text == "Loading..."` comparison -> compare against
  `lang::texts().loading` — NO: this comparison must stay robust across a language
  switch. Keep a dedicated sentinel: compare `self.text == EN.loading` — but EN
  changes post-switch. DECIDED: app keeps a `loading_sent: bool` OR compares against
  BOTH current and English loading strings. Simplest correct: replace the string
  compare with `self.displayed_city.is_empty()` (true exactly until the first result
  lands — same lifecycle: displayed_city starts "" and is set on every accepted
  result, app.rs:248). This removes the string-coupling entirely.
- app.rs:279 `format!("{} {}°C, {}% precip", ...)` ->
  `match lang::active() { Lang::Tr => format!("{} {}°C, %{} yağış", desc, temp, precip), Lang::En => format!("{} {}°C, {}% precip", desc, temp, precip) }` —
  the TR format moves % before the number (Turkish convention), so a plain format
  string swap is wrong; `tooltip_fmt` in Texts is now documentation-only.
- app.rs:310-313 four menu literals -> lang::texts() fields.
- app.rs:117 `set_tooltip("RustyWeatherPill")` — unchanged (product name).
- weather.rs ERR_TEXT (weather.rs:11): the pill error state. `WeatherInfo::ok()`
  compares `text != ERR_TEXT` (weather.rs:30) — INTERNAL sentinel, do not localise
  the stored text. The pill renders `info.text` directly, so on error the user sees
  "Err". DECIDED: keep ERR_TEXT as the internal sentinel AND as the English pill
  text; in `on_weather_result`, when `!info.ok()`, set `self.text =
  lang::texts().err.into()` for display while keeping ok() semantics intact. The
  stored/pill text is display-only; cache never stores "Err" for ok cases. (The C#
  port shows "Err" too; Turkish users see "Hata".) Cache round-trip is unaffected:
  errors are never cached (weather.rs:196-211 only writes on success path).
- forecast.rs:83, :145, :299 header format `"{} — Next 12 hours - {}"` ->
  `format!("{} — {} - {}", self.weather_desc, t.next_12_hours, self.city)` with
  t from lang::texts(); weather_desc passed in already localised (app.rs:158 uses
  `weather_description` -> change to `lang::weather_description`).
- settings.rs:282,295,300,312,321,326,335 labels; :338-340 size buttons; :356-357
  Cancel/Save; :390 message; :533 section_names array -> t.* fields; :554 tip.
- settings.rs language combo: build row (§4), load_values selection (§3), save read.
- widget.rs:158 `text: "Loading...".into()` -> `lang::texts().loading.into()`.
- No change: window class/title strings (w!() compile-time), net.rs user-agent
  "RustyWeatherPill", tooltip "RustyWeatherPill", mutex name, cache/JSON formats.

## 8. NON-ASCII / ENCODING (verified by read)

- All display paths are UTF-16: window::utf16z (window.rs:16), net wide (net.rs:19),
  GDI+ draw_string encode_utf16 (gdip.rs:89), DrawTextW with encode_utf16
  (settings.rs:548,558), tray copy_to encode_utf16 (icon.rs:21), AppendMenuW via
  utf16z (app.rs:307), MessageBoxW via utf16z (settings.rs:449-450). NO lossy or
  ASCII-only conversion anywhere on a display path. grep for to_ascii / lossy found
  nothing in src (only eq_ignore_ascii_case comparisons, which are value checks,
  not text transforms).
- gdip.rs:1 documents that Arabic/Urdu shaping already works through these wrappers
  — Turkish (Latin, no shaping) is strictly easier.
- Source encoding: every src file read shows plain UTF-8 with no BOM; build.rs and
  app.rc contain no source-encoding switches; weather.rs already contains ☀️ ≋ ❄️
  non-ASCII literals, so non-ASCII literals are proven in this codebase.
  settings.json is written by serde (write_atomic) as UTF-8; Turkish values in the
  file round-trip fine (serde handles escaping).

## 9. NOT DOING (rejected as over-engineering)

- No .ftl/.po/.json translation catalogs, no fluent, no rust-i18n, no build script
  step, no codegen.
- No `Language` trait, no provider registry, no dyn-dispatch translation layer, no
  per-widget abstraction.
- No RTL support (Turkish is LTR Latin script).
- No locale number/date formatting (Turkish uses °C, %, HH:mm identically).
- No WM_SETTINGCHANGE listener for live OS language flips (re-login required on
  Windows; re-resolved on next settings Save).
- No live repaint of already-open surfaces on language change (§5).
- No translation of internal sentinels (ERR_TEXT), window class names, JSON keys,
  cache format, URLs, user-agent, product names.
- No third language, no plurals/gender machinery, no string interpolation engine
  beyond the two tooltip format strings.
- No reflowing the dialog to measured label widths (labels stay LABEL_W=176;
  Turkish strings were chosen to fit).

## 10. FEATURE B — Pill toggle

### 10.1 Config

- New field `show_pill: bool` in `Settings` (config.rs:24 struct, which carries `#[serde(default)]` at :23).
- Default `true` in `impl Default` (config.rs:47).
- Sanitize (config.rs:85) leaves bools alone.
- Legacy test proves missing key => `true`.

### 10.2 Widget lifecycle (src/app.rs)

- `build_widget` at :139-142 sets `self.widget = None` then `Some(Widget::new(...))`.
- Gating: when `show_pill=false`, `build_widget` must leave `self.widget=None` (do not construct the Widget).
- `pos_tick` at :297-301 already guarded by `if let Some(w)` — no-ops when pill absent.
- `toggle_forecast` at :147 unchanged.
- `run_settings` success arm at :386-393 (calls `lang::set` then `apply_config` then conditional fetch on `city_changed`). When the flag flips, `run_settings` must build or drop the widget.

### 10.3 Tray click seam (app.rs:506-513)

- Current: `WM_TRAY` handler — `if lparam.0 as u32 == WM_RBUTTONUP { show_menu() }`.
- Add: when `show_pill=false`, `WM_LBUTTONUP` -> `toggle_forecast`.
- Right-click (`WM_RBUTTONUP` -> `show_menu`) unchanged.
- Pill's own left-click (widget.rs:660 `WM_LBUTTONUP`) is untouched and only fires when the pill exists.

### 10.4 Settings dialog (src/ui/settings.rs)

- Existing IDs 1001-1013 (`ID_SAVE=1001` ... `ID_UI_LARGE=1013`).
- Add `ID_LANGUAGE=1014` (combobox, reuse `combo_at`/`combo_add`/`combo_set`/`combo_sel`/`combo_item_text` from controls.rs).
- Add `ID_SHOW_PILL=1015` as a single `btn_at` toggle button reusing the exact radio-group pattern used for `ID_UI_SMALL/MEDIUM/LARGE` at settings.rs:338-340 (drawn selected via `is_selected` at :612). Label toggles / checked visual. NOT a new control framework.
- Layout constants: `CLIENT_H=770` currently (settings.rs:54) but the language row already raises it to 822; the pill row raises it again by `ROW_H` (50) -> final total **872**. `ROW_H=50`, `CTRL_H=34`, `BTN_W=128`.
- Appearance card builds rows at settings.rs:307-343; `card_bottom` at :341 = `y+32+bottom_pad`.

### 10.5 Activation

- Same as language (next surface rebuild; `run_settings` success arm builds/drops pill).

### 10.6 User terminology (authoritative)

- Pill OFF => LEFT-CLICK tray icon opens forecast.
- Control label: "Show pill in taskbar" / Turkish "Görev çubuğunda pili göster".
- Default ticked (true).

## 11. TERMINOLOGY CORRECTIONS (authoritative — user is native speaker; OVERRIDE earlier TR table values)

| English (weather.rs:357-376) | Previous TR | Corrected TR | Note |
|---|---|---|---|
| Rain showers | Sağanak yağmur | **Sağanak yağış** | |
| Snow showers | Sağanak kar | **Kar sağanağı** | |
| Thunderstorm (WMO 95) | Gök gürültülü fırtına | **Gök gürültülü fırtına** | (unchanged) |
| Thunderstorm with hail (96\|99) | Dolu fırtınası | **Dolu yağışlı fırtına** | |
| Freezing drizzle | Dondurucu çisenti | **Dondurucu çisenti** | Flag for native review (not final) |
| Freezing rain | Dondurucu yağmur | **Dondurucu yağmur** | Flag for native review (not final) |
| Snow grains | Kar taneleri | **Kar taneleri** | Flag for native review (not final) |

English table unchanged (weather.rs:357-376).
Priority note: points 2 (Turkish-I), 3 (length/clipping), 4 (Unicode in GDI+), 7 (preserve identity) are highest.

## 12. ACCEPTANCE CRITERIA (FEATURE B + i18n hardening)

1. **Longest TR descriptions vs widths**: Measure all TR `weather_description` strings and settings labels against forecast header width (forecast.rs GDI+, no ellipsis) and pill content-width. Report overflow; no widening without approval.
2. **UTF-16 round-trip**: Verify `ç ğ ı İ ö ş ü` survive `window::utf16z` + `gdip::encode_utf16` round-trip without replacement/mojibake.
3. **Release build**: `cargo build --release` produces a portable single exe, no new dependencies.
4. **No English in TR mode**: Manual eyeball on compiled exe (MANUAL, not auto-verified).
5. **No locale-aware case mapping**: No `CharUpperW`/`CharLowerW`/`LCMapString` on display or persisted text.
