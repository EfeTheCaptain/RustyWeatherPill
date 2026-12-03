# ROADMAP — Turkish language support + Pill toggle (FEATURE B)

Gate commands (every milestone): `cargo check --all-targets` (warning-free) and
`cargo test` (all passing, zero failures). Target counts: M1=31, M2=31, M3=31, M4=31, M5=32, M6=32, M7=35.
Work on top of HEAD `15aae20`, clean tree.

## M1 — Language state + persistence (backend, no UI yet)

Files: `src\lang.rs` (new: Lang enum, EN/TR Texts, LANG mutex, set/texts,
weather_description), `src\config.rs` (language field, sanitize arm, tests),
`Cargo.toml` (add `"Win32_Globalization"` to the windows features list),
`src\lib.rs` (add `pub mod lang;`).
No call sites changed yet — the app still shows English everywhere.

- lang.rs `set()`/`texts()` follow the theme::STYLE mutex pattern; `Lang` is Copy.
- `GetUserDefaultUILanguage()` helper `lang::resolve_auto() -> Lang` (Turkish when
  `langid & 0x3FF == 0x1F`, else En).
- config.rs: `language` field, default "Auto", sanitize clamps to "Auto" on any
  non-`Auto|English|Turkish` value. serde `#[serde(default)]` handles missing key.

Done when:
- `cargo check --all-targets` warning-free.
- `cargo test` passes with new config test: `{"city":"Berlin","offset_x":120,...}`
  (the legacy 0.1.4 JSON from `legacy_csharp_file_loads_with_new_defaults`) loads
  with `language == "Auto"` — extends the existing legacy test, does not replace it.
- New config test: `{"language":"klingon"}` sanitizes to `"Auto"`;
  `{"language":"Turkish"}` survives sanitize unchanged.
- New lang test: `texts()` returns EN by default; after `set(Lang::Tr)`,
  `texts().menu_settings == "Ayarlar"`; `weather_description(61)` is "Yağmur" under
  Tr and "Rain" under En.
- New lang test: TR and EN Texts have identical field sets (compile-enforced by the
  struct; test asserts TR has no empty string in any field — `TR` non-empty check).

## M2 — App + weather surfaces read the global

Files: `src\app.rs`, `src\weather.rs` (unchanged function, callers rerouted),
`src\ui\widget.rs`, `src\ui\forecast.rs`.

- app.rs run(): after `Settings::load()`, `lang::set(lang::resolve(cfg.language))`
  (a `resolve` that maps "Turkish"->Tr, "English"->En, "Auto"->resolve_auto()).
- app.rs: replace `self.text == "Loading..."` lifecycle check with
  `self.displayed_city.is_empty()` (removes string-sentinel coupling, app.rs:245).
- app.rs: menu items, tooltip format, error display text, "Loading..." initial text
  routed through lang::texts() per SPEC §7.
- app.rs run_settings Ok arm: re-run `lang::set(lang::resolve(...))` from the
  mutated cfg before `apply_config()`.
- widget.rs:158 and forecast.rs:83/145/299 routed through lang::texts();
  forecast header takes the localised `next_12_hours`.
- app.rs toggle_forecast: `weather_description` -> `lang::weather_description`.

Done when:
- `cargo check --all-targets` warning-free; `cargo test` all pass (24 existing
  untouched — the app.rs tests cover retry math only, unaffected).
- Manual smoke (developer machine, not CI): set `language` to "Turkish" in
  settings.json, launch, right-click tray: menu shows Şimdi Güncelle / Önbelleği
  Temizle / Ayarlar / Çıkış. Hover: tooltip shows Turkish description + "%... yağış".
  Left-click: popup header "Sonraki 12 saat". Kill app, set "English", relaunch:
  English everywhere. (Manual-only; recorded in LOG.)
- Pill renders "Yükleniyor..." at startup under Turkish without layout break
  (content-fit resize path, widget.rs:282).

## M3 — Settings dialog: language row + localised labels

Files: `src\ui\settings.rs` only. Depends on M1 (lang::texts) and M2 (nothing
structural, but keep serial: same tree).

- ID_LANGUAGE: i32 = 1014; row inserted after Interface size per SPEC §4;
  CLIENT_H 770 -> 822.
- All labels/buttons/section names/message/tip routed through lang::texts() with
  Turkish strings chosen for fit (SPEC §6).
- load_values(): combo selection from cfg.language (case-insensitive, unwrap_or(0)).
- save(): `cfg.language = ["Auto","English","Turkish"][sel].into();` next to ui_size.
- Dialog text is captured ONCE at `run()` entry (before build) into a local
  `let t = *lang::texts();` — Texts is a struct of &'static str, Copy-able via
  dereference; no per-paint mutex churn and no mid-dialog language flip.

Done when:
- `cargo check --all-targets` warning-free; `cargo test` all pass.
- Manual smoke at 100% and 150% DPI: dialog opens, no clipping of the Language row,
  Save/Cancel visible, tip wraps to the same 2 lines as before, dialog still fits
  1080p; the +52 px growth follows s() exactly (no hardcoded px outside s()).
- Manual smoke: Language=Turkish saved, dialog reopened, all labels Turkish,
  combobox shows Türkçe selected; Cancel reverts nothing (language untouched on
  Cancel — verify the cfg-clone-on-open / commit-on-save path keeps this true).
- Save with empty City still shows the warning MessageBox, now in the active
  language ("Şehir gerekli."), and does NOT close the dialog.

## M4 — Regression sweep + gates

Files: none new (verification only; fixes go back into M1-M3 files).

Done when:
- `cargo check --all-targets` — zero warnings.
- `cargo test` — 24 existing + M1's new tests all pass; count documented in LOG.
- Old-format check: a settings.json copied from a real 0.1.4 install (or the legacy
  test fixture) loads with language "Auto" and every other field as before — the
  extended legacy test is the machine check; the manual file is belt-and-braces.
- Weather cache with English text ("12°C ☔") from a previous run still loads and
  displays unchanged (cache format untouched — verified by reading M2 diff, no
  weather.rs cache change).
- `cargo build --release` succeeds (windows_subsystem attr + release profile unchanged).

## M5 — FEATURE B: Config show_pill field + legacy-true test

Files: `src\config.rs` (add `show_pill: bool`, Default true, sanitize no-op), `src\lib.rs` (no change).

- `Settings` struct (config.rs:24) gains `show_pill: bool`.
- `impl Default` (config.rs:47) sets `show_pill: true`.
- Sanitize (config.rs:85) leaves bools untouched.
- Legacy JSON without the key loads with `show_pill == true` (extends existing legacy test).

Done when:
- `cargo check --all-targets` warning-free.
- `cargo test` passes with new config test: legacy 0.1.4 JSON (no `show_pill` key) loads with `show_pill == true`.
- New config test: `{"show_pill":false}` survives round-trip; `{"show_pill":true}` survives.
- Gate: `cargo check --all-targets` warning-free; `cargo test` >= 31 passing (24 existing + M1's 7 + this 1), 0 failed.

## M6 — FEATURE B: Settings dialog (ID_LANGUAGE=1014 combobox + localised labels + ID_SHOW_PILL=1015 toggle + CLIENT_H 822->872)

Files: `src\ui\settings.rs`, `src\ui\controls.rs` (reuse existing combobox helpers), `src\lang.rs` (add `lbl_show_pill`, `lbl_language` already in M1).

- `ID_LANGUAGE=1014`: combobox row after Interface size, using `combo_at`/`combo_add`/`combo_set`/`combo_sel`/`combo_item_text`.
- `ID_SHOW_PILL=1015`: single `btn_at` toggle button reusing radio-group pattern (ID_UI_SMALL/MEDIUM/LARGE at settings.rs:338-340, drawn selected via `is_selected` at :612). Label: "Show pill in taskbar" / "Görev çubuğunda pili göster".
- `CLIENT_H` from 822 -> 872 (language row already at 822, pill row adds ROW_H=50).
- All labels/buttons/section names/message/tip routed through `lang::texts()` with Turkish strings chosen for fit.
- `load_values()`: combo selection from `cfg.language` (case-insensitive, unwrap_or(0)); pill toggle state from `cfg.show_pill`.
- `save()`: `cfg.language = ["Auto","English","Turkish"][sel].into(); cfg.show_pill = btn_checked(ID_SHOW_PILL);` next to `ui_size`.
- Dialog text captured ONCE at `run()` entry into `let t = *lang::texts();`.

Done when:
- `cargo check --all-targets` warning-free.
- `cargo test` all pass (>= 31 passing).
- Manual smoke at 100% and 150% DPI: dialog opens, no clipping of Language row or Show pill row, Save/Cancel visible, tip wraps to same 2 lines, dialog fits 1080p; +104 px total growth (52 from M3 + 52 here) follows `s()` exactly.
- Manual smoke: Language=Turkish + Show pill=off saved, dialog reopened, all labels Turkish, combobox shows Türkçe selected, pill toggle shows unchecked; Cancel reverts nothing.
- Save with empty City still shows warning MessageBox in active language ("Şehir gerekli."), does NOT close dialog.

## M7 — FEATURE B: App.rs pill gating + WM_TRAY left-click->forecast + terminology corrections in lang.rs + worst-case-length + UTF-16 round-trip tests

Files: `src\app.rs` (build_widget gating, run_settings rebuild/drop, WM_TRAY WM_LBUTTONUP when show_pill=false), `src\lang.rs` (terminology corrections per SPEC §11), `src\ui\forecast.rs` (measurement test hook), `src\ui\widget.rs` (measurement test hook), tests.

- `build_widget`: when `show_pill=false`, leave `self.widget=None`.
- `run_settings` success arm: after `apply_config()`, if `show_pill` flipped, call `build_widget()` (constructs or drops).
- `WM_TRAY` handler (app.rs:506-513): add `else if lparam.0 as u32 == WM_LBUTTONUP && !cfg.show_pill { toggle_forecast(); }`.
- `lang::weather_description`: update TR arms per SPEC §11 table.
- New tests:
  - Worst-case length: measure longest TR `weather_description` and settings labels vs forecast header width (GDI+ `MeasureString`) and pill content-width; assert no overflow or report measured overflow.
  - UTF-16 round-trip: `ç ğ ı İ ö ş ü` through `window::utf16z` + `gdip::encode_utf16` -> compare original.
  - Pill gating: `show_pill=false` => `build_widget` leaves `None`; `pos_tick` no-ops; WM_TRAY left-click calls `toggle_forecast`.

Done when:
- `cargo check --all-targets` warning-free.
- `cargo test` >= 34 passing (31 + 3 new), 0 failed.
- `cargo build --release` portable single exe, no new dep.
- Manual eyeball: no English in TR mode (MANUAL).
- Overflow report produced (text file or test output) for approval; no silent widening.
- UTF-16 round-trip test passes for all 7 Turkish-specific chars.
