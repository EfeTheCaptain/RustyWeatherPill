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

---

## 13. FEATURE C — Always-invisible capsule background (mandatory, no toggle)

Goal: the taskbar pill's capsule background is **always invisible**; only weather text and
emoji render over the taskbar. A faint translucent-white capsule highlight appears on hover
(modern button style). No setting, no config key, no UI row — behavior is mandatory for all
users.

### 13.1 Decisions (confirmed)

- **Background**: fully transparent (alpha = 0) outside text/glyph pixels at rest.
- **Hover feedback**: slight translucent-white capsule highlight — `fill_rounded` with
  `0x4FFFFFFF` (~31% white alpha) inside the rounded capsule path; rest at `alpha = 1`
  (invisible but hit-testable).
- **Text readability**: theme `pal.text` + `emoji_color` with grayscale anti-aliasing
  (`TextRenderingHintAntiAliasGridFit`); no shadow/halo.
- **Click/drag area**: whole rounded capsule stays clickable/hoverable/draggable (alpha = 1
  inside rounded rect for hit-testing; alpha = 0 outside so clicks pass through to taskbar).
- **Scope**: pill/capsule widget only; forecast popup unchanged (95% opaque dark chart at
  `src/ui/forecast.rs:113`).
- **No opacity slider, no new Cargo dependencies**.

### 13.2 Assumptions (Approved — coder may proceed)

- `[assumed]` No new config field (`transparent_bg`), no `Settings` struct change, no
  `settings.json` migration — existing files load unchanged.
- `[assumed]` No Settings UI row, no EN/TR labels for this feature (existing lang strings
  untouched).
- `[assumed]` Theme palette fields `pal.bg`, `pal.bg_hover`, `pal.panel` remain defined
  (forecast popup and settings dialog still use them); only the pill render path stops
  clearing with `pal.bg`/`pal.bg_hover`.
- `[assumed]` Window is created layered from birth (`WS_EX_LAYERED` fixed at creation in
  `Widget::new`); per-pixel alpha present path via `UpdateLayeredWindow` with ARGB surface.
- `[assumed]` Hit-testing uses alpha > 0 inside rounded capsule (`alpha = 1` at rest,
  `alpha = 0x4F` on hover); `SetWindowRgn` skipped entirely so corners stay anti-aliased.
- `[assumed]` `build_widget()` called once at startup; no rebuild path needed for this
  feature.
- `[assumed]` **Tray left-click behavior unchanged**: `app.rs:545` gate `!cfg.show_pill`
  remains. When `show_pill=true` (pill exists, now with invisible background), the pill's
  own `WM_LBUTTONUP` (`widget.rs:659-667`) posts `WM_WIDGET_CLICK` → `toggle_forecast()`.
  Tray left-click only triggers forecast when `show_pill=false` (no pill widget). This is
  the pre-FEATURE C design; no new gating semantics (`widget.is_some()` etc.) introduced.

### 13.3 Win32 Mechanism (verified against repository)

Rejected alternatives:
1. `CreateRoundRectRgn` / `SetWindowRgn` (`src/ui/widget.rs:526-530`): defines capsule
   outline only; background remains opaque (`widget.rs:547`).
2. `WS_EX_LAYERED` + `SetLayeredWindowAttributes(..., LWA_ALPHA)`
   (`src/ui/forecast.rs:100,113`): applies uniform alpha to entire window, fading text/icons
   with background.
3. `WS_EX_LAYERED` + `SetLayeredWindowAttributes(..., LWA_COLORKEY)`: incompatible with
   `TextRenderingHintClearTypeGridFit` and `SmoothingModeAntiAlias` (`src/ui/gdip.rs:55-56`);
   ClearType blends glyph edges with key color → visible fringes; also breaks whole-capsule
   hit-testing and prevents translucent hover feedback.

Chosen mechanism — **Per-pixel alpha layered window (`WS_EX_LAYERED` + `UpdateLayeredWindow`)**:
- Window creation (`src/ui/widget.rs:186`): `WS_EX_LAYERED | WS_EX_NOACTIVATE |
  WS_EX_TOOLWINDOW | WS_EX_TOPMOST` (always, no conditional).
- Surface (`src/ui/gdip.rs`): top-down 32bpp DIB section (`CreateDIBSection`, negative
  height) wrapped in GDI+ `PixelFormat32bppPARGB` (`0x000E_200B`, **premultiplied**) via
  `GdipCreateBitmapFromScan0(w, h, w * 4, 0x000E_200B, Some(bits), &mut bmp)`. **Fixes**:
  1. Format: `0x000E_200B` (PARGB) — correct GDI+ constant per `gdipluspixelformats.h`
     (index 11 + PAlpha bit); previous `0x000E_200A` was malformed (ARGB index 10 +
     PAlpha) causing silent draw no-op → zero bits committed → invisible widget.
  2. Stride: explicit `w * 4` (not `0`) — required when `scan0` non-null.
  3. **No premultiply loop** in `present()` or `render_buffer()` — GDI+ already produced
     premultiplied output; double-premultiply collapsed capsule to near-black (hover 63%
     pure black). Text alpha=255 cores survived → specks visible.
  4. ULW error logging: `present()` checks BOOL return; on failure `GetLastError()` →
     `%LOCALAPPDATA%\WeatherPill\debug.log` (matches `config::dir()` at `src/config.rs:116`).
     Single line: `timestamp ULW err=0x{:X}`. No diagnostic probe code shipped — orchestrator
     screen-capture histograms verify (rest: text-color cluster present; hover: mean luminance
     UP, not black).
- Hit-testing & capsule shape:
  - Clear full DIB to `0x0000_0000` (`alpha = 0` outside rounded corners passes clicks
    through to taskbar).
  - Fill rounded-capsule path (`fill_rounded`) with `0x0100_0000` (`alpha = 1/255`,
    visually invisible, `alpha > 0` so DWM/User32 delivers hover/click/drag anywhere inside
    capsule) at rest; on hover, `0x4FFFFFFF` (~31% translucent white) modern-button
    highlight. **Current on-disk bug**: rest capsule uses `0xFF00_0000` (opaque black) —
    must be corrected to `0x0100_0000`.
  - Skip `update_region()` (`SetWindowRgn`) entirely — rounded corners stay anti-aliased.
- Presentation timing & flush:
  - **Flush**: `render_buffer()` calls `GdipFlush(g)` after all drawing, before surface
    store, so GDI+ scan0 writes are visible to `UpdateLayeredWindow`.
  - **Construction** (`Widget::new`): `render_buffer()` → `update_visibility()` (which calls
    `sync_position` → `position_core` → sets `last_rect`) → **then** first `invalidate()`
    / `present()`.
  - **Reposition** (`position_core`): after `MoveWindow`, **immediately call
    `invalidate()`** so ULW content moves with window (ULW `pptDst` from `GetWindowRect`).
  - **Drag** (`drag_to`): after updating `last_rect`, call `position_core(false)` (no raise)
    to move window, then `invalidate()` to present — smooth drag without waiting for 1 s tick.
  - **Weather/hover/any render change**: `render_buffer()` → `invalidate()`.
- Dependencies: uses only Win32 APIs already enabled in `Cargo.toml`
  (`Win32_UI_WindowsAndMessaging`, `Win32_Graphics_Gdi`, `Win32_Graphics_GdiPlus`).

### 13.4 File-Level Task Decomposition

1. **Task 1 (`src/ui/gdip.rs`)** — no dependencies.
   - Fix A (surface fmt/stride): `LayeredSurface::new` passes `stride = w * 4` and
     `PixelFormat32bppPARGB` (`0x000E_200B`) — not `stride = 0` / `0x0026_200A`.
     **Correct constant per `gdipluspixelformats.h`**: index 11 + PAlpha bit.
   - Fix B (remove premultiply): drop `premultiplied: Cell<bool>` and the entire premultiply
     loop in `present()`. PARGB surface → GDI+ writes premultiplied; double-premultiply was
     collapsing capsule to near-black.
   - Fix C (ULW error logging dir): `present()` checks `UpdateLayeredWindow` BOOL; on
     `FALSE`, `GetLastError()` → append `%LOCALAPPDATA%\WeatherPill\debug.log` (matches
     `config::dir()` at `src/config.rs:116`, not `RustyWeatherPill`). Single line:
     `timestamp ULW err=0x{:X}`. No temporary probe code shipped.
   - Seam: `LayeredSurface::new(w, h)` RAII; `graphics()` → `Graphics`
     (`TextRenderingHintAntiAliasGridFit`); `present(hwnd)` pure ULW.
   - Acceptance: compiles warning-free; existing `Bitmap::new`/`Graphics::from_bitmap`
     (solid-mode) unchanged (forecast / settings dialog).

2. **Task 2 (`src/ui/widget.rs`)** — depends on Task 1.
   - Fix A (rest capsule alpha): `render_buffer` fill `0x0100_0000` (not `0xFF00_0000`).
   - Fix B (construction present timing): `Widget::new` order:
     `resize_to_content` → `render_buffer` → `update_visibility` (→ `sync_position` →
     `position_core` → sets `last_rect`) → **then** first `invalidate()`.
   - Fix C (reposition present): `position_core` after `MoveWindow` **immediately calls
     `invalidate()`** so ULW content follows window.
   - Fix D (drag present): `drag_to` after updating `last_rect` calls
     `position_core(false)` (no raise) then `invalidate()` — smooth drag, no 1 s tick wait.
   - Fix E (GDI+ flush): `render_buffer` calls `GdipFlush(g)` after drawing, before
     surface store.
   - **Remove premultiply call** in `render_buffer` (Task 1 Fix B).
   - Seam: `Widget::new` creates `WS_EX_LAYERED` window; `render_buffer` draws+flushes
     → stores surface; `invalidate` → `present`; `paint`/`update_region` no-op;
     hover/drag/repos trigger re-render+present.
   - Acceptance: capsule invisible at rest; hover `0x4FFFFFFF` (LIGHTER, translucent white);
     text/emoji crisp; click/drag whole capsule; clicks outside pass through; drag smooth;
     forecast unchanged.

3. **Task 3 (`src/app.rs`)** — depends on Task 2.
   - Seam: `build_widget()` creates layered widget unconditionally; no config branch.
   - **No tray gate change** — `app.rs:545` `!cfg.show_pill` left intact (user: restore
     previously working feature only).
   - Acceptance: app starts, pill renders invisible background + hover glow; `cargo check
     --all-targets` warning-free; `cargo test` pass.

---

## 14. SETTINGS DIALOG — Save-stay-open + Live relabel + Show-pill button widen

### 14.1 Problem Statement

Three settings-only issues (pill widget untouched):

1. **Save button closes the dialog** — user wants "Apply and stay open": Save commits+persists but window stays open. Closing afterwards (Cancel/X/Esc) must not undo already-saved values, and must not discard post-last-Save edits silently into cfg (they simply never saved).
2. **Show-pill toggle button text too small in Turkish** — "Görev çubuğunda pili göster" (28 chars) exceeds CTRL_W=220 at current DPI scaling. **User explicitly chose: widen button to fit text** (not wrap, not fixed constant — measured width at current DPI).
3. **Language labels must rename immediately on Save while window stays open** — when user changes language and clicks Save, all labels/buttons/combo items/section headers/tip text in the open dialog must switch to the new language instantly, without closing/reopening the dialog. Edit field contents (city, offsets) and combo selections must be preserved.

### 14.2 Save-stay-open + Live Relabel — Mechanism Design

**Current flow** (settings.rs L408-471, app.rs L403-438):
- `save()` reads all controls → commits to host cfg (L457-468) → persists via `cfg.save()` (L469) → `finish(Ok)` → `DestroyWindow` (L470, L492-499)
- `app.rs run_settings()` clones orig cfg → calls `settings::run()` → ONLY on `Ok`: `lang::set()`, `apply_config()`, `pill_changed? build_widget()`, `city_changed? fetch_weather(forced)`

**Design decision**: Save triggers **live apply** (persist + re-apply theme/language/pill/city immediately), window stays open, `finish()` NOT called. Cancel/X/Esc → `finish(Cancel)` → window closes, `run_settings` sees `Cancel` → does NOT re-apply (already applied by Save), timers restart, widget resumes. Post-last-Save edits are in controls only; closing via Cancel discards them silently (never committed).

**IMMEDIATE RELABEL on Save** (replaces "labels refresh on reopen"): When Save commits a language change, the open dialog's labels/buttons/combos must switch to the new language **live**. The mechanism:

- After `lang::set(new_lang)` in `save()`, call a new `relabel_controls()` that does **in-place `SetWindowText` per child control**. This preserves: typed edit contents (city, offsets, font size), combo selections (font family, graph scale, language), show-pill toggle state, UI-size selection, and focus. No destroy/recreate, no flicker, "stays open" UX intact.
- **Labels**: `lbl()` stores each created label HWND in `self.label_hwnds: [HWND; N_LABELS]` (new fixed array in `Dialog`). `relabel_controls` iterates this array with new texts from `lang::texts()`. No GetDlgItem needed.
- **Buttons** (Save, Cancel, UI-size×3, Show-pill): `SetWindowText` by known ID (GetDlgItem works for buttons) + `InvalidateRect` to trigger `WM_DRAWITEM` with new text.
- **Language combo**: clear items via `SendMessageW(hwnd, CB_RESETCONTENT, 0, 0)` (new `controls::combo_clear(hwnd)` helper), re-add three items from new `lang::texts()`, restore selection index.
- **Section headers**: drawn in `WM_ERASEBKGND` from `self.section_names` array — update array and `InvalidateRect` header areas.
- **Tip**: drawn in `WM_ERASEBKGND` from `lang::texts().tip` — `InvalidateRect` the `tip_rect`.

**Exact mechanism**:
- `save()`: read controls → commit to cfg → detect `lang_changed = new_language != old_language` → `lang::set(lang::resolve(&cfg.language))` → **capture `old_cfg = self.host().cfg().clone()` BEFORE commit** → commit new cfg → `self.host().apply_live(&old_cfg)` → `cfg.save()` → **if `lang_changed` call `self.relabel_controls()`** → return early (no `finish`).
- `relabel_controls(&mut self)`: iterate `self.label_hwnds` with `controls::set_text(hwnd, new_text)`; for each button ID call `controls::set_text(GetDlgItem(...), new_text)` + `InvalidateRect`; for language combo: `controls::combo_clear(hwnd)` + re-add 3 items + `combo_set` to saved index; update `self.section_names` from `lang::texts()` + `InvalidateRect` headers; `InvalidateRect(tip_rect)`.
- **SettingsHost trait**: add `fn apply_live(&mut self, old_cfg: &Settings);` — App implements: `lang::set(lang::resolve(&self.cfg.language))` (new cfg), `apply_config()`, `if old_cfg.show_pill != self.cfg.show_pill { build_widget() }`, `if old_cfg.city != self.cfg.city { fetch_weather(true) }`. Replaces the removed `Ok` arm logic.
- `ID_SAVE` handler (L668): unchanged, calls `self.save()`.
- `ID_CANCEL` (L669): unchanged → `finish(Cancel)`.
- `WM_CLOSE` (L704-707): unchanged → `finish(Cancel)`.
- `app.rs run_settings()`: **remove the `if result == SettingsResult::Ok` block (L417-428)** entirely. After `settings::run(self)` returns (always `Cancel` now), just re-arm timers and resume widget (L429-435). The live apply + relabel already happened inside Save. Remove `orig` clone (L415).
- `ID_SAVE` handler (L668): unchanged, calls `self.save()`.
- `ID_CANCEL` (L669): unchanged → `finish(Cancel)`.
- `WM_CLOSE` (L704-707): unchanged → `finish(Cancel)`.
- `app.rs run_settings()`: **remove the `if result == SettingsResult::Ok` block (L417-428)** entirely. After `settings::run(self)` returns (always `Cancel` now), just re-arm timers and resume widget (L429-435). The live apply + relabel already happened inside Save. Remove `orig` clone (L415) and `city_changed`/`pill_changed` logic (now handled live in Save).

**Edge case**: User opens settings, changes language to Turkish, clicks Save → live apply + relabel to Turkish, dialog stays open. Changes city, clicks Save again → live apply (city fetch). Clicks Cancel → dialog closes, both saves persisted. Correct.

**Esc key**: Add explicit `WM_KEYDOWN` / `VK_ESCAPE` → `finish(Cancel)` in `Dialog::message` (matches approved "Esc cancels"). One match arm.

### 14.3 Show-pill Button Widen — Mechanism Design

**Current**: `btn_at(ID_SHOW_PILL, lbl_show_pill, CTRL_X, y, CTRL_W, 32)` at settings.rs:355. `CTRL_W=220` (L48). `draw_button` (controls.rs:412) uses `DT_VCENTER | DT_SINGLELINE | DT_CENTER`. No text measurement anywhere.

**Turkish text**: "Görev çubuğunda pili göster" (28 chars). At 14pt Segoe UI, ~7px/char = ~196px + padding ≈ 210px. At 150% DPI: 220*1.5=330px button width, text ~294px — fits but tight. At 100%: 220px button, text ~196px — fits with ~10px padding each side (acceptable). **Decision: Widen button to measured width at current DPI + 24px padding (12px each side), clamped to client area**.

**Mechanism**: Add text measurement utility in `controls.rs` using `GetTextExtentPoint32` (or `DrawText` with `DT_CALCRECT`). Measure text at current font + DPI, compute button width = measured_text_width + 24px padding. Clamp to max `CLIENT_W - CTRL_X - M` (585 - 208 - 24 = 353 logical px). This gives:
- 100%: measured ~196px + 24 = 220px (same as current, text fits)
- 125%: measured ~245px + 24 = 269px (was 275px, slightly narrower but fine)
- 150%: measured ~294px + 24 = 318px (was 330px, fits comfortably in 353px clamp)
- Client width = 585, CTRL_X = 208, so button ends at 208+318=526. Right margin = 585-526=59px (fits at all DPIs since `s()` scales both).

**EN verification**: "Show pill in taskbar" (22 chars, ~154px) + 24 = 178px button at 100% — reasonable, not absurd. At 150%: ~231px + 24 = 255px.

**Height**: Stays 32 (single line). No `CLIENT_H` growth needed. `draw_button` unchanged (no `wrap` param, no `DT_WORDBREAK`).

**Other TR labels**: Sanity-checked `lbl_font_size` ("Yazı boyutu (pt)", 15 chars), `lbl_graph_scale` ("Grafik ölçeği", 13), `lbl_ui_size` ("Arayüz boyutu", 13), `lbl_city` ("Şehir", 5), `small` ("Küçük", 3) — all fit `LABEL_W=176` and button widths. **Only show-pill widens** [assumed].

### 14.4 Extra Fixes (concretely tied only)

Per "Allow extra fixes" (other settings UI fixes allowed only if concretely tied change):

- **None identified**. The live-relabel and button-widen changes touch: `save()`, `relabel_controls()` (new), `WM_KEYDOWN`, `build()` (button width measurement), `CLIENT_H` (unchanged), `run_settings()` (Ok arm removal). No other control exhibits clipping, focus loss, or persistence bugs. Freeze on other controls stands.

### 14.5 Files and Functions Changed

| File | Function/Location | Change |
|------|-------------------|--------|
| `src/ui/settings.rs` | `Dialog` struct (L74-89) | Add `label_hwnds: [HWND; 7]` (7 labels: city, offset_x, offset_y, font_family, font_size, graph_scale, ui_size, language, show_pill — actually 9; use `Vec<HWND>` or fixed array with const count) |
| `src/ui/settings.rs` | `lbl()` (L244-249) | Store returned HWND into `self.label_hwnds` array by index |
| `src/ui/settings.rs` | `save()` (L408-471) | Capture `old_cfg = self.host().cfg().clone()` BEFORE commit; after commit: `lang::set(...)`; `self.host().apply_live(&old_cfg)`; `cfg.save()`; if `lang_changed` call `self.relabel_controls()`; **remove** `self.finish(SettingsResult::Ok)`; return early |
| `src/ui/settings.rs` | `relabel_controls(&mut self)` (new, after `save()`) | Iterate `self.label_hwnds` → `controls::set_text(hwnd, new_text)`; buttons by ID → `SetWindowText` + `InvalidateRect`; language combo: `controls::combo_clear(hwnd)` + re-add 3 items + restore selection; `self.section_names` update + `InvalidateRect` headers; `InvalidateRect(tip_rect)` |
| `src/ui/settings.rs` | `Dialog::message` `WM_COMMAND` `ID_SAVE` (L668) | Unchanged (calls `self.save()`) |
| `src/ui/settings.rs` | `Dialog::message` `WM_KEYDOWN` (new arm) | `WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 => self.finish(SettingsResult::Cancel)` |
| `src/ui/settings.rs` | `build()` `ID_SHOW_PILL` `btn_at` (L355) | Compute measured width via `controls::measure_text_at_dpi(self.font, lang::texts().lbl_show_pill, (96.0 * self.scale) as u32)`, add 24px padding, clamp to `CLIENT_W - CTRL_X - M`, pass calculated `btn_w` instead of `CTRL_W` |
| `src/ui/settings.rs` | `CLIENT_H` (L55) | **Unchanged at 872** (no wrap, no height increase) |
| `src/ui/controls.rs` | New function `measure_text_at_dpi(font: HFONT, text: &str, dpi: u32) -> i32` | Creates temp HDC, selects font, `GetTextExtentPoint32` (or `DrawText DT_CALCRECT`), returns width in pixels |
| `src/ui/controls.rs` | New function `combo_clear(hwnd: HWND)` | `SendMessageW(hwnd, CB_RESETCONTENT, 0, 0)` — clears all items from owner-draw combobox |
| `src/app.rs` | `SettingsHost` trait (L33-37) | Add `fn apply_live(&mut self, old_cfg: &Settings);` |
| `src/app.rs` | `App::apply_live` (impl SettingsHost) | `lang::set(lang::resolve(&self.cfg.language))`; `self.apply_config()`; `if old_cfg.show_pill != self.cfg.show_pill { self.build_widget(); }`; `if old_cfg.city != self.cfg.city { self.fetch_weather(true); }` |
| `src/app.rs` | `run_settings()` (L403-438) | **Remove** `if result == SettingsResult::Ok` block (L417-428); remove `orig` clone (L415); keep timer re-arm + widget resume (L429-435) |

### 14.6 Acceptance Checks (Manual)

1. **Save stays open**: Open settings, change city, click Save → dialog remains open, city persists after reopen.
2. **Values persist across reopen**: Change language to Turkish, Save → dialog stays open, close via X, reopen settings → Turkish selected, labels Turkish.
3. **Post-Save unsaved edit discarded by Cancel**: Change city, Save, change city again (no Save), click Cancel → reopen settings → first saved city shows, second edit gone.
4. **Live relabel on language Save**: English mode, open settings, change language to Turkish, click Save → all labels/buttons/combo items/section headers/tip **instantly** become Turkish while dialog stays open; edit fields (city, offsets) keep their text; font/graph/language combos show correct selections.
5. **TR show-pill button fully readable**: Turkish mode, settings open → "Görev çubuğunda pili göster" fully visible in widened button, no clipping at 100%, 125%, 150% DPI.
6. **EN show-pill button not absurd**: English mode → "Show pill in taskbar" fits in measured-width button (wider than before but reasonable).
7. **Pill toggle still works**: Toggle button flips visual state, Save persists, pill shows/hides after Save (live apply).
8. **Esc closes as Cancel**: Press Esc in settings → dialog closes, no save.
9. **Live apply**: Change language, Save → tray menu / tooltip / forecast immediately Turkish without closing dialog.
10. **DPI 100% / 150%**: Dialog fits, no clipping, widened button works at both scales.

### 14.7 Assumptions (require user approval)

- `[assumed]` Live apply on Save is the correct "Apply and stay open" semantics (no saved-once flag, no deferred apply). `[decided]`
- `[assumed]` **Immediate relabel via in-place `SetWindowText` per child** is the chosen live-relabel mechanism (not destroy/recreate children or whole dialog). Preserves all edit state, focus, selections. `[decided]`
- `[assumed]` **Measured-width widen (GetTextExtentPoint32 + 24px padding, clamped)** is the chosen fit mechanism (not wrap, not fixed constant). `CLIENT_H` stays 872. `[decided]`
- `[assumed]` Only `ID_SHOW_PILL` button widens; other TR labels fit current widths. `[decided]`
- `[assumed]` Esc → Cancel via explicit `WM_KEYDOWN` handler (not relying on `IsDialogMessage`). `[decided]`
- `[assumed]` `app.rs run_settings()` `Ok` arm removal is safe (live apply + relabel in Save covers all cases). `[decided]`
- `[assumed]` No other settings dialog changes needed (feature freeze on other controls; extra fixes only if concretely tied). `[decided]`
- `[assumed]` Language combo item list is static (Auto/English/Turkish ↔ Otomatik/İngilizce/Türkçe); no dynamic list change needed beyond relabeling the three items. `[assumed]`
- `[assumed]` Section headers and tip text repaint via `InvalidateRect` on next `WM_ERASEBKGND` (drawn from `lang::texts()` at paint time). `[assumed]`
- `[assumed]` Owner-drawn buttons (Save, Cancel, UI-size, Show-pill) pick up new text via `GetWindowText` in `WM_DRAWITEM` after `SetWindowText` updates the window text. `[assumed]`

---

*End of SPEC addition. Pill (FEATURE C) remains done/accepted per LOG 2026-12-14.*

---

*End of SPEC addition. Pill (FEATURE C) remains done/accepted per LOG 2026-12-14.*