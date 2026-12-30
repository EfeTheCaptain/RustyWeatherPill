# CHANGES

Append-only log of user requests, mistakes reported, and decisions.
Answers and request text are recorded verbatim.

---

## 2026-11-28 — Feature request: Turkish language support

**User said (verbatim):**
> commit and then add full Turkish language support. Make sure language can be
> selected in the settings. ask for design. Do not ask anything till you finish.
> If you have questions, ask your planners. Keep it minimal and basic, try to
> solve it as little and basic possible, don't overengineer it; don't break the
> working app.

**Classification:** new feature (not a spec change, not a mistake report).

**Orchestrator notes:**
- Nothing to commit: working tree was clean at `15aae20` (the previous refactor
  was already committed).
- "ask for design" + "ask your planners" + "Do not ask anything till you finish"
  => the planner owns the design and the orchestrator must NOT put questions to
  the user. The planner brief says so explicitly.
- "ask for design" is read as asking the PLANNER for the design, not as a request
  to pause and present a design question back to the user.
- Constraints carried into the planner brief: minimum surface, no new
  dependencies, no translation framework, persisted settings.json must stay
  backward compatible, and the working app must not regress
  (gates: `cargo check --all-targets` warning-free, `cargo test` at 24 passed).
- Design questions routed to the planner: language model + values + default,
  string inventory, lookup mechanism, persistence contract, dialog layout delta,
  when a language change takes effect, whether Auto-detect is worth one extra
  `windows` crate feature flag, non-ASCII/UTF-16 path proof.

**Affected running work:** none (no other task in flight; reviewer lane idle).

---

## 2026-11-28 — Localisation quality requirements on the Turkish work (spec change)

**User said (verbatim, abridged to the requirements — full text in the session log):**
> Things English-speaking developers can easily get wrong: (1) Turkish isn't English with
> translated words ... Weather terminology needs to sound natural to a Turkish speaker.
> (2) The infamous Turkish I problem — I ı İ i. Never assume English casing rules work for
> Turkish. (3) Turkish words are often longer. This is probably the biggest visual trap for
> this particular application ... The developers should specifically test the longest Turkish
> descriptions. Watch for: text extending beyond the pill, overlapping weather icons, popup
> labels getting clipped, graph labels colliding, tooltips becoming unreadable. Don't
> sacrifice the compact design just to accommodate longer words. (4) Turkish characters aren't
> optional: ç ğ ı İ ö ş ü ... they use native Windows rendering through GDI+ ... test the
> actual compiled executable, not just inspect the source code. A successful Rust compilation
> doesn't guarantee correct Unicode rendering. (5) Weather descriptions need cultural and
> linguistic accuracy ... Have a Turkish speaker review the weather terminology. (6) Date and
> time presentation: Pazartesi ... 24-hour time, DD.MM.YYYY, comma decimal separators,
> localised month names. Don't accidentally change the actual weather location's timezone.
> Language and regional formatting are related but not the same setting. (7) Don't break the
> application's identity — lightweight, native, compact, portable exe, no browser engine.
> (8) Don't overlook the small UI elements: tray context menu, tooltips, forecast popup,
> weather descriptions, error messages, loading messages, settings labels, hover text,
> notifications. The user shouldn't encounter English accidentally while using Turkish mode.
> (9) Test difficult weather conditions (heavy rain, thunderstorms, snow, fog) because their
> Turkish descriptions are longer.
> Priority: 2, 3, 4 and 7 above everything else.
> Goal: make it feel like the application was originally designed for Turkish users, without
> losing what makes the original appealing.

**Classification:** spec change to in-flight work (A2 path (b)), not an implementation bug.

**Verified against the tree before acting (orchestrator, read-only):**
- Turkish-I exposure: nothing in `src\` does locale-sensitive case conversion. The only case
  mapping is `controls.rs:540` `to_lowercase()` (font-name sort) and `controls.rs:525` /
  `settings.rs:380,471` / `config.rs:102` / `taskbar.rs:24,35` / `displays.rs:155,164` /
  `app.rs:416,537` `eq_ignore_ascii_case`, all comparing ASCII literals. Rust's
  `to_lowercase`/`to_uppercase` are NOT locale-aware, so the Turkish-I bug is currently
  UNREACHABLE here. Guard rule: never introduce `CharUpperW`/`CharLowerW`/`LCMapString` or
  locale-aware case mapping on display or persisted text.
- Strings the user listed that DO NOT EXIST in this app: Feels like, Humidity, Wind, UV Index,
  Mostly cloudy, Scattered showers, day names, month names, Today/Tomorrow. The forecast
  popup shows temperatures, precip % and hour labels only; `datetime.rs` `weekday()` is
  numeric and internal. So date/month localisation is NOT in scope (would violate
  "don't overengineer"). Timezone logic must remain untouched (already a spec ban).
- Weather description table: `weather.rs:357-376`, 16 arms. No "Mostly clear" arm; WMO 1 is
  "Mainly clear".
- Point 10 (no needless weather refetch on a language save): ALREADY SATISFIED at
  `app.rs:386-392` — the refetch is gated on `city_changed`, so a language-only save does not
  touch the network.
- `DT_END_ELLIPSIS` is already used by the owner-drawn control text paths
  (`controls.rs:410,455,512`), so dialog control labels degrade with an ellipsis rather than
  hard-clipping. The GDI+ forecast header has no such protection.

**Terminology corrections adopted (user-provided translations are authoritative):**
- Rain showers: "Sağanak yağmur" -> "Sağanak yağış"
- Snow showers: "Sağanak kar" -> "Kar sağanağı"
- Thunderstorm: -> "Gök gürültülü fırtına" (MGM-style, not the shortened "Gök gürültülü")
- Thunderstorm with hail: -> "Dolu yağışlı fırtına" (natural, and shorter than the literal)
- Flagged for native review rather than invented by the team: Freezing drizzle
  ("Dondurucu çisenti"), Freezing rain ("Dondurucu yağmur"), Snow grains ("Kar taneleri").
- NOT added (do not exist in the UI): Hissedilen, Nem, Rüzgâr, UV İndeksi, Çok bulutlu.

**New acceptance criteria added to the work:**
1. Worst-case-length test: the longest Turkish description ("Dolu yağışlı gök gürültülü
   fırtına" / "Parçalı bulutlu") must be measured against the forecast popup header width and
   the pill content-width path; report the measured overflow if any. Compact design must not
   be sacrificed — no window widening without approval.
2. Round-trip test that all seven of ç ğ ı İ ö ş ü survive `window::utf16z` and the GDI+
   `encode_utf16` path byte-for-byte.
3. Release `cargo build --release` must still produce the portable single exe, unchanged
   profile, no new dependency (identity preservation).
4. Visual/visual-equivalence check on the COMPILED exe, not only the source. Automated ceiling
   is (2); the human eyeball on Turkish mode is a one-time manual step and is recorded as such
   rather than claimed as verified.
5. No English left visible in Turkish mode across: tray menu, tooltip, forecast popup, loading
   and error text, settings labels, message box.

**Affected running work:** slice 1 (lang core + app/widget/forecast wiring) is IN FLIGHT on
coder-combo-1. Per the waiting protocol nothing was sent to it mid-run; its report will be
judged by `git diff` + gates, then the terminology and length corrections are applied in the
same session. Slice 2 (settings dialog) is re-briefed before dispatch with these corrections.
Not affected: the persistence design, the dialog layout delta, the activation model, the
"don't touch timezone/format settings" rule (already spec'd), and all existing behaviour.

---

## 2026-11-28 — Feature request: pill toggle in the tray right-click menu

**User said (verbatim):**
> add, "Show pill in taskbar" also in the right click context menu of the tray icon right
> click, with ✔️ character (not emoji, I don't know the character.) toggleable

**Classification:** new feature (additive; no spec conflict with the shipped Turkish work).

**Orchestrator notes:**
- "✔️ character (not emoji)" is read as: show a check mark that reflects the current state.
  Implemented with the NATIVE Win32 menu check state (`MF_CHECKED` / `MF_STRING`), which
  Windows itself paints as a plain monochrome tick in the item's left gutter. This is
  definitively not an emoji and needs no glyph in the source, so it cannot fall back to a
  colour emoji font. No "✔" character is embedded in any string.
- The menu is rebuilt on every right-click (`show_menu`, app.rs:307-322), so the check state
  is always current with zero extra bookkeeping.
- The label REUSES the existing `lang::texts().lbl_show_pill` (EN "Show pill in taskbar",
  TR "Görev çubuğunda pili göster") — the same string as the Settings checkbox. No new
  `lang.rs` field, so the localised table is untouched and both surfaces stay in sync.
- Clicking it flips `cfg.show_pill`, sanitizes, saves, and calls `build_widget()` (which
  already constructs or drops the pill from `cfg.show_pill`), so one call both shows and
  hides. Turning the pill OFF also closes an open forecast popup, since that popup is
  anchored to the pill — mirroring the existing `WM_WIDGET_FULLSCREEN` cleanup.
- Placement: between "Clear Cache" and "Settings".

**Affected running work:** none (Turkish i18n + pill toggle are already gated green at 35
tests and the portable exe in `dist/` is built; this is a follow-up on a clean tree).

---

## 2026-11-28 — Bug report: pill stuck on "Loading..." after off/on toggle

**User said (verbatim):**
> right click, Show pill in taskbar, toggle off and then on doesn't survive the widget
> working state. It gets stuck in "loading..."

**Classification:** bug/mistake report in the just-shipped tray-menu toggle (route to coder).

**Root cause (orchestrator, read-only):** `Widget::new` (widget.rs:144-165) seeds the pill
with `text: lang::texts().loading`, `code: -1`. Live weather reaches the pill only via
`set_weather` (widget.rs:238), called from `on_weather_result` (app.rs:258). Toggling the
pill OFF drops the widget (`build_widget` leaves `self.widget = None`); meanwhile weather
ticks keep updating the App's own `self.text`/`self.code`. Toggling ON calls `build_widget`
(app.rs:140-145), which constructs a FRESH widget still on "Loading...", and `set_weather`
does not re-fire until the next fetch (up to 5 min) — so the pill appears stuck loading.

**Fix:** `build_widget` seeds the new widget with the App's current `self.text`/`self.code`
via `set_weather` (which early-returns if unchanged, so a genuine loading state is
preserved). app.rs only.

**Regression check (manual):** toggle the pill off, wait for a weather tick, toggle on —
the pill must show the current temperature, not "Loading...".

## Bug report � transparent pill missing 2026-12-14

User words: "confirmed it is still broken. DO NOT try to manually fix it. Follow the orchestrator's procedure."
Prior symptom: "it's gone completely. There is no task pill widget. only the task tray icon. Also clicking on the tray icon doesn't do anything."
Classification: (c) Bug/mistake report. Route: investigate -> planner corrects SPEC s13 -> CODER implements -> reviewer verifies. No orchestrator hand-edits to source.

## Bug report 2 � pill window present but zero pixels 2026-12-14

User words: "taskbar widget is not there."
Evidence (orchestrator probe): process running/responding; WeatherPillWidget window exists, visible, exstyle 0x08080088 (LAYERED set), rect 83x39 at taskbar; PrintWindow(PW_RENDERFULLCONTENT) capture = 0/3237 non-zero pixels. Present path (UpdateLayeredWindow) evidently failing/rejected silently (results discarded with let _ =).
Classification: (c) Bug. Route: researcher diagnose -> planner correct SPEC -> CODER fix -> audit -> release cycle. No orchestrator hand-edits.

## Bug report 3 � round2 build still zero pixels 2026-12-14

User prompt (previous): "taskbar widget is not there."
After round-2 fix (present-after-MoveWindow, premultiply-at-render-end, ULW error logging) + full release cycle: process running, window 83x39 visible, PrintWindow(PW_RENDERFULLCONTENT) still 0/3237 non-zero, AND no debug.log created => UpdateLayeredWindow is NOT failing (would have logged). So either present commits transparent pixels (drawing never reaches DIB bits), or PrintWindow cannot capture layered windows (probe invalid). Next diagnosis must distinguish: screen-pixel capture (BitBlt of screen rect) vs PrintWindow; verify DIB bits content directly (readback probe) before more code changes.

## Bug report 4 � round3 PARGB build flat dark, no text 2026-12-14

User instruction followed: docs checked, diagnosis applied (PARGB, stride w*4, no premultiply loop, flush, WeatherPill log dir), audit PASS, full release cycle done.
Orchestrator screen BitBlt after relaunch: rect shows UNIFORM 0x1C1C1C x3237 both REST and HOVER, mean 84.0, lighttext_hits=0. No transparent wallpaper, no text, no hover change. Worse/different failure than round2 (hover black was 63%). Suggests PARGB+stride surface presents opaque-ish wrong content or GDI+ PARGB writes different layout (maybe bitmap flips/offsets drawing outside visible rows, or clear color interpreted premultiplied wrong). debug.log (WeatherPill dir) check pending in diagnosis.
Route: researcher -> planner -> CODER -> audit -> release+screen proof. No manual fix.

## 2026-12-14 05:44:37
- USER SAID: "pill is ok. That's the issue of settings button"
- Scope change: stop all pill work; settings Save must stay open; Turkish show-pill button text must fit (dynamic wrap preferred, widen if not).


## 2026-12-14 05:47:36
- USER SAID: "Apply and stay open"; USER SAID: "if wrap possible, wrap, if not whatever works"


## 2026-12-14 06:09:53
- USER SAID: 'Rename immediately'
- USER SAID: 'Widen button instead'
- USER SAID: 'Allow extra fixes'
- Scope/design change: settings labels must relabel live on Save; show-pill button widens instead of wraps; planner may include other settings UI fixes if needed. Pill stays done/untouched.

## 2026-12-29 (post-release feedback)
USER (verbatim): 'It doesn't match with the general theme of the app. Instead Use the same graph popup but switch the view to 7 day forecast, should be able to switch back and forth between the 2 view.'
CHANGE: remove the separate 7-day popup window; render the 7-day forecast as a second view INSIDE the existing graph popup window, with a control to switch back and forth between the 12-hour graph view and the 7-day view. Same theme/size as the graph.

## 2026-12-30 (feedback round 2)
USER (verbatim): 'Good. You stacked days as rows. Columns would look nicer, Turn them into columns Each day should have it's own island (drawn with border stroke). Also let's increase 12h range to 24hr. Bold font option in settings is overlapped by show pill in taskbar. Text in the graph view is too small. Add options to adjust them and have each option aligned properly.'
CHANGES: (1) Week view: 7 columns, each day in its own bordered island card; (2) graph range 12h -> 24h; (3) FIX settings layout: bold toggle overlaps show-pill row; (4) new setting(s) to adjust graph text size, settings rows properly aligned.

## 2026-12-30 (feedback round 3 - week view polish)
USER (verbatim): 'Good progress.. Too much empty space though, we can increase line space between rows. Also increase default font size this section. Also it's bit unclear what is what. Today 10C 4C 0%. 0% is obvious. 10C max and 4C min ? We can add max min text. Also bit more visualization. Maybe add representative emoji/icon for each day ?'
CHANGES: week-view islands only - (1) distribute rows to fill island height (no dead bottom space); (2) larger week-view type where it fits; (3) label temps Max/Min (arrow fallback if it does not fit the island width); (4) weather emoji per day. Graph view, global text-scale default and tray icons untouched.
