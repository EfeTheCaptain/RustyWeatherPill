//! App orchestrator, port of WeatherPill/Program.cs + Overlay orchestration onto the
//! TaskbarPray AppHost pattern: a hidden top-level window owning the widget, timers, and the
//! weather pipeline. The window is NOT message-only — WM_SETTINGCHANGE and the TaskbarCreated
//! broadcast are only delivered to real top-level windows.

use crate::config::Settings;
use crate::lang;
use crate::ui::forecast::{Forecast, ForecastPayload, WM_FORECAST_RESULT, WM_GRAPH_SIZE};
use crate::ui::icon::{TrayIcon, WM_TRAY};
use crate::ui::settings::{self, SettingsHost};
use crate::ui::theme;
use crate::ui::weather_icons::{self, WeatherIcon};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, REG_VALUE_TYPE,
};
use crate::ui::widget::{Widget, WM_WIDGET_CLICK, WM_WIDGET_FULLSCREEN, WM_WIDGET_MENU, WM_WIDGET_MOVED};
use crate::ui::window::{self, WindowHandler};
use crate::weather::{Client, WeatherInfo};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, DispatchMessageW, GetMessageW, GetCursorPos,
    KillTimer, PostMessageW, PostQuitMessage, RegisterWindowMessageW, SetForegroundWindow,
    SetTimer, TranslateMessage, TrackPopupMenuEx, MENU_ITEM_FLAGS, MF_CHECKED, MF_STRING,
    MSG, TPM_RIGHTBUTTON, TPM_VERTICAL, TPMPARAMS, WM_APP, WM_COMMAND,
    WM_DESTROY, WM_LBUTTONUP, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER, WS_POPUP,
};
use crate::native::displays;

const TIMER_POS: usize = 1; // 30 s: reposition / fullscreen visibility, TaskbarPray pattern
const TIMER_WEATHER: usize = 2; // 5 min: refresh weather (cache governs actual fetch rate)
const TIMER_RETRY: usize = 3; // one-shot-ish retry while the last fetch failed

/// A fetch older than this is treated as stalled (WinHTTP timeouts total ~24-40 s), so a new
/// attempt may start. Its late result is discarded by sequence number.
const FETCH_STUCK_MS: u128 = 45_000;
const RETRY_MIN_MS: u32 = 60_000;
const RETRY_MAX_MS: u32 = 5 * 60 * 1000;

fn next_retry_ms(current: u32) -> u32 {
    current.saturating_mul(2).clamp(RETRY_MIN_MS, RETRY_MAX_MS)
}

fn fetch_is_stuck(elapsed: std::time::Duration) -> bool {
    elapsed.as_millis() >= FETCH_STUCK_MS
}

fn autostart_enabled() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false; };
    let path = exe.to_string_lossy().to_string();
    let mut key = HKEY::default();
    let res = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            None,
            KEY_READ,
            &mut key,
        )
    };
    if !res.is_ok() {
        return false;
    }
    let mut len: u32 = 0;
    let ok = unsafe {
        RegQueryValueExW(key, w!("RustyWeatherPill"), None, None, None, Some(&mut len))
    }
    .is_ok();
    if !ok {
        unsafe { let _ = RegCloseKey(key); }
        return false;
    }
    let mut buf = vec![0u8; len as usize];
    let mut ty = REG_VALUE_TYPE::default();
    let ok2 = unsafe {
        RegQueryValueExW(
            key,
            w!("RustyWeatherPill"),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr()),
            Some(&mut len),
        )
    }
    .is_ok();
    if !ok2 || ty != REG_SZ {
        unsafe { let _ = RegCloseKey(key); }
        return false;
    }
    let units: Vec<u16> = unsafe {
        std::slice::from_raw_parts(buf.as_ptr() as *const u16, len as usize / 2).to_vec()
    };
    let n = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    let value = String::from_utf16_lossy(&units[..n]).to_string();
    if !value.eq_ignore_ascii_case(&path) {
        unsafe { let _ = RegCloseKey(key); }
        return false;
    }
    unsafe { let _ = RegCloseKey(key); }
    true
}

fn set_autostart(on: bool) {
    let Ok(exe) = std::env::current_exe() else { return };
    let path = exe.to_string_lossy().to_string();
    let mut key = HKEY::default();
    let open_res = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            None,
            KEY_SET_VALUE,
            &mut key,
        )
    };
    if !open_res.is_ok() {
        return;
    }
    if on {
        let value_w = w!("RustyWeatherPill");
        let data = window::utf16z(&path);
        let mut bytes: Vec<u8> = Vec::with_capacity(data.len() * 2);
        for u in data {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        let set_res = unsafe { RegSetValueExW(key, value_w, None, REG_SZ, Some(&bytes)) };
        if !set_res.is_ok() {
            unsafe { let _ = RegCloseKey(key); }
            return;
        }
    } else {
        let del_res = unsafe { RegDeleteValueW(key, w!("RustyWeatherPill")) };
        let _ = del_res;
    }
    unsafe { let _ = RegCloseKey(key); }
}

/// Weather fetch result; lparam = Box<WeatherInfo> raw.
const WM_WEATHER_RESULT: u32 = WM_APP + 5;

const CMD_FORCE_UPDATE: usize = 1001;
const CMD_SETTINGS: usize = 1002;
const CMD_EXIT: usize = 1003;
const CMD_CLEAR_CACHE: usize = 1004;
const CMD_TOGGLE_PILL: usize = 1005;
const CMD_TOGGLE_STARTUP: usize = 1006;

pub struct App {
    pub cfg: Settings,
    hwnd: HWND,
    widget: Option<Box<Widget>>,
    tray: Option<TrayIcon>,
    client: std::sync::Arc<Client>,
    text: String,
    code: i32,
    icon_kind: Option<WeatherIcon>,
    displayed_city: String,
    fetch_seq: u64,
    fetch_started: Option<std::time::Instant>,
    retry_ms: u32,
    retry_pending: bool,
    settings_open: bool,
    forecast: Option<Box<Forecast>>,
    taskbar_created_msg: u32,
}

impl App {
    pub fn run() {
        unsafe {
            use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let cfg = Settings::load();
        lang::set(lang::resolve(&cfg.language));
        theme::apply(&cfg.theme, &cfg.font_family, cfg.font_scale());

        let app = Box::new(Self {
            cfg,
            hwnd: HWND::default(),
            widget: None,
            tray: None,
            client: std::sync::Arc::new(Client::new()),
            text: lang::texts().loading.into(),
            code: -1,
            icon_kind: None,
            displayed_city: String::new(),
            fetch_seq: 0,
            fetch_started: None,
            retry_ms: RETRY_MIN_MS,
            retry_pending: false,
            settings_open: false,
            forecast: None,
            taskbar_created_msg: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
        });
        let app = Box::leak(app); // lives for the process; freed by the OS at exit

        let hwnd = window::create(
            w!("WeatherPillApp"),
            w!("RustyWeatherPill"),
            Default::default(),
            WS_POPUP, // top-level, never shown
            0,
            0,
            0,
            0,
            None,
            app as *mut Self,
        )
          .expect("app window");
            app.hwnd = hwnd;
            app.tray = Some(TrayIcon::new(hwnd));
            if let Some(t) = &mut app.tray {
                // C# NotifyIcon Text = "WeatherPill": tooltip + the tray icon's accessible name.
                t.set_tooltip("RustyWeatherPill");
            }
        app.build_widget();
        app.fetch_weather(false);

        unsafe {
            SetTimer(Some(hwnd), TIMER_POS, 30_000, None);
            SetTimer(Some(hwnd), TIMER_WEATHER, 5 * 60 * 1000, None);
        }

        // Message loop.
        let mut msg = MSG::default();
        unsafe {
            while GetMessageW(&mut msg, None, 0, 0).into() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    fn build_widget(&mut self) {
        self.widget = None; // drop the old window/hooks first
        if self.cfg.show_pill {
            let text = self.text.clone();
            let code = self.code;
            let mut widget = Widget::new(self.hwnd, &self.cfg);
            // Carry the current weather across a rebuild (pill toggled off/on) so it
            // does not revert to "Loading..." until the next fetch. set_weather early-
            // returns when text+code are unchanged, so a genuine loading state is kept.
            widget.set_weather(&text, code);
            self.widget = Some(widget);
        }
    }

    /// Spawn a synchronous fetch on a worker thread; the result is posted back.
    /// 5-minute ticks rely on the 45-minute cache, matching the C# refresh timer.
    /// Forecast popup toggle (C# ToggleForecast): open above the pill or close the open one.
    fn toggle_forecast(&mut self) {
        if self.settings_open {
            return;
        }
        if let Some(f) = &mut self.forecast {
            if f.alive() {
                f.close_graph(); // WM_GRAPH_SIZE cleanup lands right after
                self.forecast = None;
                return;
            }
            self.forecast = None;
        }
        let (gw, gh) = self.cfg.graph_size();
        let desc = lang::weather_description(self.code);
        let f = Forecast::new(
            self.hwnd,
            self.widget.as_ref().map(|w| w.hwnd).unwrap_or_default(),
            &self.cfg.city,
            &desc,
            self.cfg.graph_text_bold,
            self.cfg.graph_text_scale,
            self.client.clone(),
            gw,
            gh,
        );
        self.forecast = Some(f);
    }

    fn fetch_weather(&mut self, force: bool) {
        // A result is not the only way out of a fetch: if the HTTP attempt stalls (network
        // change, dead proxy), this timeout lets a fresh attempt start. The stale worker is
        // ignored by sequence number when it finally posts.
        if !force && self.fetch_started.is_some_and(|t| !fetch_is_stuck(t.elapsed())) {
            return;
        }
        self.fetch_seq = self.fetch_seq.wrapping_add(1);
        let seq = self.fetch_seq;
        self.fetch_started = Some(std::time::Instant::now());
        self.retry_pending = false; // the timer is now a watchdog for this attempt
        // Watchdog: if no result arrives, TIMER_RETRY fires after the stall threshold and
        // fetch_weather() replaces the attempt. The timer is killed/rebased on every result.
        unsafe {
            let _ = SetTimer(
                Some(self.hwnd),
                TIMER_RETRY,
                (FETCH_STUCK_MS as u32).saturating_add(1_000),
                None,
            );
        }
        let client = self.client.clone();
        let city = self.cfg.city.clone();
        let target = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            // A panic must never strand the in-flight latch: post an error result instead.
            let info = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut info = client.get_weather(&city, force);
                // One-shot hourly read (not a poll) so the tray tooltip can show the current
                // precipitation chance alongside type and temperature. Skip it when the
                // forecast already failed: the tooltip is not updated on error anyway, and a
                // second doomed request would only delay the retry.
                if info.ok() {
                    info.precip_pct =
                        client.get_hourly(&city).first().map(|h| h.precip_pct).unwrap_or(0);
                }
                info
            }))
            .unwrap_or_else(|_| WeatherInfo::err());
            let info = Box::new(info);
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(target as *mut _)),
                    WM_WEATHER_RESULT,
                    WPARAM(seq as usize),
                    LPARAM(Box::into_raw(info) as isize),
                );
            }
        });
    }

    /// Port of Overlay.RefreshWeatherAsync: swap in fresh text; on failure keep the last good
    /// reading unless nothing has been shown yet or the city changed underneath us.
    fn on_weather_result(&mut self, seq: u64, info: WeatherInfo) {
        if seq != self.fetch_seq {
            return; // a stalled attempt finished after a newer one started
        }
        self.fetch_started = None;
        if info.ok() {
            self.retry_ms = RETRY_MIN_MS;
            self.retry_pending = false;
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_RETRY);
            }
        } else {
            // Retry automatically so a restored connection is picked up in ~1 minute,
            // backing off to at most 5 minutes while the network stays down.
            let delay = self.retry_ms;
            self.retry_pending = true;
            unsafe {
                let _ = SetTimer(Some(self.hwnd), TIMER_RETRY, delay, None);
            }
            self.retry_ms = next_retry_ms(delay);
        }
        if info.ok() || self.displayed_city.is_empty() || self.displayed_city != self.cfg.city {
            // Display-only localisation: the stored/cached value stays the "Err" sentinel
            // (WeatherInfo::ok compares against it); a translated value never enters the cache.
            self.text = if info.ok() { info.text.clone() } else { lang::texts().err.into() };
            self.code = info.code;
            self.displayed_city = self.cfg.city.clone();
        }
        if let Some(w) = &mut self.widget {
            w.set_weather(&self.text, self.code);
        }
        self.sync_tray_icon();
        self.sync_tray_tooltip(&info);
    }

    /// Swap the tray icon when the weather condition actually changed. Driven by the
    /// existing weather-refresh path (no extra timer/poll): the WMO code is bucketed to
    /// one of six icons and compared with the one currently applied.
    fn sync_tray_icon(&mut self) {
        let Some(kind) = weather_icons::for_code(self.code) else { return };
        if self.icon_kind == Some(kind) {
            return;
        }
        if let Some(tray) = &mut self.tray {
            if let Some(icon) = weather_icons::load(kind) {
                tray.set_icon(icon);
                self.icon_kind = Some(kind);
            }
        }
    }

    /// Update the tray tooltip on hover: weather type, temperature, precipitation chance.
    fn sync_tray_tooltip(&mut self, info: &WeatherInfo) {
        if !info.ok() {
            return;
        }
        let desc = lang::weather_description(info.code);
        let text = match lang::active() {
            lang::Lang::Tr => format!("{} {}°C, %{} yağış", desc, info.temp_c, info.precip_pct),
            lang::Lang::En => format!("{} {}°C, {}% precip", desc, info.temp_c, info.precip_pct),
        };
        if let Some(tray) = &mut self.tray {
            tray.set_tooltip(&text);
        }
    }

    /// Weather text now: forced fetch (Force Update) or cached timing tick.
    fn refresh_tick(&mut self, force: bool) {
        self.fetch_weather(force);
    }

    fn pos_tick(&mut self) {
        if let Some(w) = &mut self.widget {
            w.tick();
        }
    }

    /// The pill's right-click and the tray icon's click both open this menu
    /// (C# ContextMenuStrip: Force Update / Settings / Exit; Rust adds Clear Cache).
    fn show_menu(&mut self) {
        // A modal dialog runs its own message loop that still dispatches tray clicks; suppress
        // the menu while settings are open (TaskbarPray AppHost.showMenu).
        if self.settings_open {
            return;
        }
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let add = |flags: MENU_ITEM_FLAGS, id: usize, text: &str| {
                let wide = window::utf16z(text);
                let _ = AppendMenuW(menu, flags, id, windows::core::PCWSTR(wide.as_ptr()));
            };
            add(MF_STRING, CMD_FORCE_UPDATE, lang::texts().menu_force_update);
            add(MF_STRING, CMD_CLEAR_CACHE, lang::texts().menu_clear_cache);
            let show = self.cfg.show_pill;
            let pill_flag = if show { MF_CHECKED } else { MF_STRING };
            add(MF_STRING | pill_flag, CMD_TOGGLE_PILL, lang::texts().lbl_show_pill);
            let startup = autostart_enabled();
            let start_flag = if startup { MF_CHECKED } else { MF_STRING };
            add(MF_STRING | start_flag, CMD_TOGGLE_STARTUP, lang::texts().lbl_start_windows);
            add(MF_STRING, CMD_SETTINGS, lang::texts().menu_settings);
            add(MF_STRING, CMD_EXIT, lang::texts().menu_exit);

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            // Required for the menu to dismiss when clicking elsewhere (classic tray-menu quirk).
            let _ = SetForegroundWindow(self.hwnd);
            // Exclude the taskbar strip: menus clip to the monitor (not work area), and the
            // taskbar z-band would hide any rows placed under it. Both the tray icon and the
            // pill live inside that strip, so the cursor point itself must be excluded.
            let point_rect = RECT { left: pt.x, top: pt.y, right: pt.x, bottom: pt.y };
            let exclude = displays::at_point(pt)
                .map(|m| {
                    let (b, w) = (m.bounds, m.work);
                    if w.bottom < b.bottom {
                        RECT { left: b.left, top: w.bottom, right: b.right, bottom: b.bottom }
                    } else if w.top > b.top {
                        RECT { left: b.left, top: b.top, right: b.right, bottom: w.top }
                    } else if w.left > b.left {
                        RECT { left: b.left, top: b.top, right: w.left, bottom: b.bottom }
                    } else {
                        point_rect
                    }
                })
                .unwrap_or(point_rect);
            let params = TPMPARAMS {
                cbSize: std::mem::size_of::<TPMPARAMS>() as u32,
                rcExclude: exclude,
            };
            let _ = TrackPopupMenuEx(
                menu,
                TPM_RIGHTBUTTON.0 | TPM_VERTICAL.0,
                pt.x,
                pt.y,
                self.hwnd,
                Some(&params),
            );
            let _ = DestroyMenu(menu);
        }
    }

    fn command(&mut self, id: usize) {
        match id {
            CMD_FORCE_UPDATE => self.refresh_tick(true),
            CMD_CLEAR_CACHE => {
                self.client.clear_cache();
                self.refresh_tick(true);
            }
            CMD_SETTINGS => self.run_settings(),
            CMD_EXIT => self.exit(),
            CMD_TOGGLE_PILL => {
                self.cfg.show_pill = !self.cfg.show_pill;
                if !self.cfg.show_pill {
                    // The popup is anchored to the pill; its anchor is about to go away.
                    if let Some(f) = &mut self.forecast {
                        if f.alive() {
                            f.close_graph();
                        }
                    }
                    self.forecast = None;
                }
                self.cfg.sanitize();
                self.cfg.save();
                self.build_widget();
            }
            CMD_TOGGLE_STARTUP => {
                let on = !autostart_enabled();
                set_autostart(on);
            }
            _ => {}
        }
    }

    /// Modal settings (AppHost.RunSettings pattern): pause the widget + timers, run the
    /// nested loop, then re-apply and rearm. A changed city/emoji set re-fetches forced.
    fn run_settings(&mut self) {
        if self.settings_open {
            return;
        }
        self.settings_open = true;
        if let Some(w) = &mut self.widget {
            w.pause();
        }
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_POS);
            let _ = KillTimer(Some(self.hwnd), TIMER_WEATHER);
        }
        let _ = settings::run(self);
        unsafe {
            SetTimer(Some(self.hwnd), TIMER_POS, 30_000, None);
            SetTimer(Some(self.hwnd), TIMER_WEATHER, 5 * 60 * 1000, None);
        }
        if let Some(w) = &mut self.widget {
            w.resume();
        }
        self.pos_tick();
        self.settings_open = false;
    }

    /// Re-apply theme + widget layout/style from the (possibly mutated) cfg without raising
    /// windows — TaskbarPray AppHost.LivePreview, minus the prayer recompute.
    fn apply_config(&mut self) {
        theme::apply(&self.cfg.theme, &self.cfg.font_family, self.cfg.font_scale());
        let current = self
            .widget
            .as_ref()
            .and_then(|w| w.device_name())
            .unwrap_or("")
            .to_string();
        let wanted = self.cfg.monitor_device_name.clone().unwrap_or_default();
        if !current.eq_ignore_ascii_case(&wanted) {
            self.build_widget();
            return;
        }
        if let Some(w) = &mut self.widget {
            w.apply_layout(&self.cfg);
        }
        self.pos_tick();
    }

    #[allow(dead_code)] // wired to the Exit menu command above
    fn exit(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_POS);
            let _ = KillTimer(Some(self.hwnd), TIMER_WEATHER);
            let _ = KillTimer(Some(self.hwnd), TIMER_RETRY);
        }
        self.forecast = None; // Widget/Forecast Drop destroys the windows
        self.widget = None;
        if let Some(tray) = &mut self.tray {
            tray.remove();
        }
        unsafe { PostQuitMessage(0) };
    }
}

impl SettingsHost for App {
    fn cfg(&mut self) -> &mut Settings {
        &mut self.cfg
    }

    /// Re-apply the (mutated-in-place) config without raising windows.
    fn apply(&mut self) {
        self.apply_config();
    }
    /// Live-apply from settings Save (window stays open): language, theme/layout,
    /// pill rebuild on toggle, forced city refetch. Close time no longer re-applies.
    fn apply_live(&mut self, old_cfg: &Settings) {
        lang::set(lang::resolve(&self.cfg.language));
        self.apply_config();
        if old_cfg.show_pill != self.cfg.show_pill {
            self.build_widget();
        }
        if old_cfg.city != self.cfg.city {
            self.fetch_weather(true);
        }
        if let Some(f) = &mut self.forecast {
            if f.alive() {
                let (gw, gh) = self.cfg.graph_size();
                f.apply_config(
                    self.cfg.graph_text_bold,
                    self.cfg.graph_text_scale,
                    gw,
                    gh,
                );
            }
        }
    }
}

impl WindowHandler for App {
    fn message(&mut self, _hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_TIMER => {
                match wparam.0 {
                    TIMER_POS => self.pos_tick(),
                    TIMER_WEATHER => self.refresh_tick(false),
                    // Watchdog for an in-flight attempt, or the backoff retry after a failure.
                    // Ignore a timer message that was already queued when a success killed it.
                    TIMER_RETRY if self.fetch_started.is_some() || self.retry_pending => {
                        self.refresh_tick(false)
                    }
                    _ => {}
                }
                Some(LRESULT(0))
            }
            WM_WEATHER_RESULT => {
                let info = *unsafe { Box::from_raw(lparam.0 as *mut WeatherInfo) };
                self.on_weather_result(wparam.0 as u64, info);
                Some(LRESULT(0))
            }
            WM_WIDGET_CLICK => {
                self.toggle_forecast();
                Some(LRESULT(0))
            }
            WM_FORECAST_RESULT => {
                // The widget died before the worker finished: free the payload, skip the paint.
                let payload = unsafe { Box::from_raw(lparam.0 as *mut ForecastPayload) };
                if let Some(f) = &mut self.forecast {
                    if f.alive() {
                        f.set_forecast(*payload);
                    }
                }
                Some(LRESULT(0))
            }
            WM_GRAPH_SIZE => {
                let w = (lparam.0 & 0xFFFF_FFFF) as i32;
                let h = (lparam.0 >> 32) as i32;
                if w >= 320 && h >= 190 && (self.cfg.graph_w != w || self.cfg.graph_h != h) {
                    self.cfg.graph_w = w;
                    self.cfg.graph_h = h;
                    self.cfg.save();
                }
                self.forecast = None;
                Some(LRESULT(0))
            }
            WM_WIDGET_MENU => {
                self.show_menu();
                Some(LRESULT(0))
            }
            WM_TRAY => {
                // Classic NotifyIcon callback: lParam is the mouse message. The menu is a
                // right-click action only — hover/moves (WM_MOUSEMOVE) must not open it.
                // Left-click opens the forecast only when the pill is off (the pill's own
                // left-click, widget.rs:660, fires only while the pill exists).
                if lparam.0 as u32 == WM_RBUTTONUP as u32 {
                    self.show_menu();
                } else if lparam.0 as u32 == WM_LBUTTONUP as u32 && !self.cfg.show_pill {
                    self.toggle_forecast();
                }
                Some(LRESULT(0))
            }
            WM_COMMAND => {
                self.command(wparam.0 & 0xFFFF);
                Some(LRESULT(0))
            }
            WM_WIDGET_MOVED => {
                self.cfg.widget_offset = (wparam.0 as i32).clamp(0, 2000);
                self.cfg.sanitize();
                self.cfg.save();
                Some(LRESULT(0))
            }
            WM_WIDGET_FULLSCREEN => {
                // The pill hides itself behind a fullscreen app; close the forecast popup
                // too so it can't stay above the fullscreen layer.
                if let Some(f) = &mut self.forecast {
                    if f.alive() {
                        f.close_graph();
                    }
                }
                self.forecast = None;
                Some(LRESULT(0))
            }
            WM_SETTINGCHANGE => {
                // Follow Windows' light/dark flip only when the user left the theme on "Auto".
                if lparam.0 != 0 {
                    let s = unsafe { windows::core::PCWSTR(lparam.0 as *const u16).to_string() }
                        .unwrap_or_default();
                    if s == "ImmersiveColorSet" && self.cfg.theme.eq_ignore_ascii_case("Auto") {
                        theme::apply(&self.cfg.theme, &self.cfg.font_family, self.cfg.font_scale());
                        if let Some(w) = &mut self.widget {
                            w.rerender();
                        }
                    }
                }
                None
            }
            m if m == self.taskbar_created_msg && m != 0 => {
                if let Some(tray) = &mut self.tray {
                    tray.readd();
                }
                self.build_widget(); // Explorer restarted -> old owner window is gone
                self.refresh_tick(false);
                Some(LRESULT(0))
            }
            WM_DESTROY => unsafe {
                PostQuitMessage(0);
                Some(LRESULT(0))
            },
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn retry_backoff_doubles_and_caps() {
        assert_eq!(next_retry_ms(RETRY_MIN_MS), 120_000);
        assert_eq!(next_retry_ms(120_000), 240_000);
        assert_eq!(next_retry_ms(240_000), RETRY_MAX_MS);
        assert_eq!(next_retry_ms(RETRY_MAX_MS), RETRY_MAX_MS);
    }

    #[test]
    fn a_fetch_older_than_the_timeout_is_stuck() {
        assert!(!fetch_is_stuck(Duration::from_secs(1)));
        assert!(!fetch_is_stuck(Duration::from_millis(FETCH_STUCK_MS as u64 - 1)));
        assert!(fetch_is_stuck(Duration::from_millis(FETCH_STUCK_MS as u64)));
    }
}

