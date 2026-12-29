# ROADMAP — Graph popup 7-day view (replaces separate 7-day window)

Baseline (verified 2026-12-29, HEAD `b813446`): `cargo check --all-targets` 0 warnings;
`cargo test` **44 passed / 0 failed**. Target after MS1: **46 passed / 0 failed**.
Gate every milestone: `cargo check --all-targets` (0 warnings), `cargo test` (0 failed).
Design and seams: `docs/SPEC.md` (line refs there are HEAD b813446).

## Dispatch order and file ownership

| Task | File(s) owned | Depends on | Wave |
|---|---|---|---|
| T3 | `src\lang.rs` | — | 1 (parallel with T1) |
| T1 | `src\ui\forecast.rs` (+ `src\ui\gdip.rs` only if §3.5 needs a no-wrap/ellipsis format) | T3 (`btn_12h` key, compile-level only) | 1 |
| T2 | `src\app.rs`, `src\ui\mod.rs`, delete `src\ui\daily.rs` | T1 (`ForecastPayload`, `set_forecast`) | 2 (after T1 lands) |

- No two tasks share a file. T1 and T2 are serialised **by the seam**, not by file overlap:
  T2 must not compile against the old `Forecast`/`Vec<HourlyEntry>` payload.
- T1 and T2 must land in the same tree state (SPEC §2): a payload-type change without the
  `app.rs` cast change is UB. Run the gate only after T2.
- T3 is trivially small; it may be folded into T1's wave but stays its own task.

## MS1 — Graph popup gains the 7-day view (single atomic landing: T3 + T1 + T2)

Goal: separate daily window removed; graph popup switches between 12-hour graph and
7-day list with the top-right button; one payload carries both lists.

Work:
- T3 `lang.rs`: `btn_12h` field in `Texts` (EN "12 hours", TR "12 saat"); extend existing
  non-empty tests for EN and TR.
- T1 `forecast.rs`: `ForecastPayload`; worker fetches hourly then daily, posts one payload;
  `ForecastView` enum; `set_forecast`; `effective_view` (pure) and `week_row_h` (pure);
  `toggle_view`; `draw_week`; button label by view and `switch_enabled()` gating in
  press, release, draw, cursor; delete `WM_DAILY_OPEN`; move the 3 label tests from
  `daily.rs`; add `effective_view_matrix` and `week_row_h_fits_window`.
- T2 `app.rs`: remove `daily` field, init, the four `self.daily = None;` sites
  (L427, L492, L586, L624) and the two in `toggle_forecast` (L168, L172); delete
  `open_daily` and the three `WM_DAILY_*` arms; `WM_FORECAST_RESULT` casts to
  `ForecastPayload` and calls `set_forecast`; fix imports (L8, L9, L16).
  `src\ui\mod.rs`: delete `pub mod daily;`. Delete `src\ui\daily.rs`.

Done when:
- `cargo check --all-targets` 0 warnings; `cargo test` **46 passed, 0 failed**; `src\ui\daily.rs`
  deleted and `grep -r "WM_DAILY\|open_daily\|Daily::" src` empty; `weather.rs`, `Cargo.toml` unchanged.
- Manual: pill click → graph shows "7 days" button; click → same window shows 7 rows and
  "12 hours" button; click → back to graph; no close and no refetch on the button.
- Manual: body click or Esc closes in either view; network off shows no-forecast within ~16 s, still closable.
- Manual TR: "12 saat"/"7 gün" labels; longest TR description stays on one line at 480 and 360 px; at 320 px the description column is hidden with no overflow.
- `cargo build --release` succeeds.

## MS2 — Release and record (no code)

Work: orchestrator records the change in `docs/LOG.md` and `docs/CHANGES.md` (already
logged). Run `cargo build --release`, run the MS1 manual checklist on the release exe.

Done when:
- Release exe starts; pill renders; graph opens; 7-day view and back work.
- No `daily` string or window remains in `src` (grep gate from MS1).
- `docs/LOG.md` records the MS1 manual results, including the Sequence 5 offline check.
