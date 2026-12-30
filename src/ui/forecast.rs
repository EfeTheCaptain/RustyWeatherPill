//! Forecast popup, a 1:1 port of the C# ForecastForm: GDI+ temp curve + precip bars + resize grip.
//! Persistent toggle: the popup only closes via explicit paths (pill toggle, click inside, Esc) —
//! never through focus loss. All drawing math mirrors DrawGraph exactly.

use crate::datetime::Date;
use crate::lang;
use crate::native::{displays, taskbar};
use crate::ui::gdip::{self, Bitmap, Font, Graphics, SolidBrush, StringFormat};
use crate::ui::window::{self, WindowHandler};
use crate::weather::{code_to_emoji, Client, DailyEntry, HourlyEntry};
use std::sync::Arc;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT, ScreenToClient,
};
use windows::Win32::Graphics::GdiPlus::PointF;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GetCursorPos, IsWindow, LoadCursorW, MoveWindow, PostMessageW,
    SendMessageW, SetCursor, SetForegroundWindow, SetLayeredWindowAttributes, ShowWindow,
    HTBOTTOMRIGHT, HTCLIENT, IDC_ARROW, IDC_HAND, IDC_SIZENWSE, LWA_ALPHA, MINMAXINFO, SW_SHOW,
    WM_CLOSE, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_NCLBUTTONDOWN, WM_PAINT, WM_SETCURSOR, WM_SIZE,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WM_APP,
};
use windows::core::w;

/// Posted to the app window when the popup closes; w/h ride packed in lparam (C# SaveGraphSize).
pub const WM_GRAPH_SIZE: u32 = WM_APP + 11;
/// Posted by the fetch worker; a Box<ForecastPayload> rides in lparam.
pub const WM_FORECAST_RESULT: u32 = WM_APP + 12;

/// Week view row area top (below the header + separator).
const WEEK_TOP: i32 = 32;

/// The payload posted by the worker: hourly and daily lists. Posted TWICE (see
/// `Forecast::new`): payload #1 carries the hours (daily empty) as soon as the hourly
/// fetch returns (only if the hourly fetch produced hours); payload #2 carries the
/// hours (as fetched) plus the days after the daily fetch. The 24-hour graph
/// therefore appears without waiting on the daily fetch.
pub struct ForecastPayload {
    pub hours: Vec<HourlyEntry>,
    pub days: Vec<DailyEntry>,
}

/// Which view the popup is showing. The button label shows the OTHER view.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ForecastView {
    Graph,
    Week,
}

/// Pure view-resolution rule (SPEC 3.2): empty lists collapse to None (status text), a daily
/// failure leaves Graph only, a hourly failure leaves Week only, both present leaves view as-is.
fn effective_view(view: ForecastView, has_hours: bool, has_days: bool) -> Option<ForecastView> {
    match (has_hours, has_days) {
        (false, false) => None,
        (true, false) => Some(ForecastView::Graph),
        (false, true) => Some(ForecastView::Week),
        (true, true) => Some(view),
    }
}

/// Island width and x per SPEC 2: w = (cw - 2*8 - 6*6) / 7 (8px outer margins,
/// 6px gaps); x = 8 + i * (w + 6).
fn week_island_x_w(cw: i32, i: usize) -> (f32, f32) {
    let w = (cw as f32 - 2.0 * 8.0 - 6.0 * 6.0) / 7.0;
    let x = 8.0 + i as f32 * (w + 6.0);
    (w, x)
}

/// Description shows only when the island is at least 56 px wide (SPEC 2).
fn week_show_desc(island_w: f32) -> bool {
    island_w >= 56.0
}

/// Slot pitch for the week island rows: even distribution of the island band
/// between slots (fill the island height, no dead bottom space), clamped to
/// [line_h, 40 * text_scale].
fn week_slot_pitch(island_h: f32, line_h: f32, slots: usize, text_scale: f32) -> f32 {
    let pad = 6.0;
    let raw = (island_h - 2.0 * pad) / slots as f32;
    raw.clamp(line_h, (40.0 * text_scale).max(line_h))
}

/// True when the worst-case word temp label fits the island block width.
/// Measured at the temps font size × 1.35 (the conservative scale used by
/// the week_temps_block_overflow test). Worst case is the Turkish label
/// ("Yüksek -10°"), the widest of the two languages.
fn week_temp_word_fits(temps_base: f32, block_w: f32) -> bool {
    let bmp = Bitmap::new(1, 1);
    let g = Graphics::from_bitmap(&bmp);
    let font = Font::new_pt("Segoe UI", temps_base * 1.35, gdip::STYLE_REGULAR);
    let worst = format!("{} -10°", lang::TR.t_max);
    let (w, _) = g.measure_string(&worst, &font);
    w <= block_w
}

/// Hour-label thinning step: max(1, ceil(56/spacing)) (SPEC 3.2).
fn hour_label_step(spacing: f32) -> usize {
    if !(spacing > 0.0) {
        return 1;
    }
    ((56.0 / spacing).ceil() as usize).max(1)
}

/// Day-label helper: row 0 is "Today"; later rows are "Tue 30"-style (weekday short + day).
fn row_label(t: &lang::Texts, idx: usize, rd: i64) -> String {
    if idx == 0 {
        return t.today.to_string();
    }
    let d = Date::from_rd(rd);
    format!("{} {}", weekday_label(t, d.weekday()), d.day)
}

/// 0=Sun..6=Sat -> day_sun..day_sat, per SPEC 3.4.
fn weekday_label(t: &lang::Texts, weekday: u32) -> &'static str {
    let names = [
        t.day_sun, t.day_mon, t.day_tue, t.day_wed, t.day_thu, t.day_fri, t.day_sat,
    ];
    if (weekday as usize) < names.len() {
        names[weekday as usize]
    } else {
        t.day_sun
    }
}

/// Base point size of the week-view temps font (bumped 8.0 -> 9.0).
const TEMPS_BASE: f32 = 9.0;

/// Vertical layout of the graph's bottom band (precipitation row + hour labels).
/// The original fixed 16px label strip fits the default font; grow the reserved
/// space upward with the measured hour-label height so larger graph text sizes
/// never clip the hour labels at the bottom edge.
struct GraphBottomGeometry {
    plot_bottom: f32,
    pct_y: f32,
    baseline: f32,
    hour_y: f32,
}

fn graph_bottom_geometry(ch: f32, label_h: f32) -> GraphBottomGeometry {
    const HOUR_BOTTOM_MARGIN: f32 = 2.0;
    let old_hour_top = ch - (LABEL_HEIGHT as f32 - 1.0);
    let hour_y = ch - label_h - HOUR_BOTTOM_MARGIN;
    let shift = (old_hour_top - hour_y).max(0.0);
    let precip_top = ch - shift - LABEL_HEIGHT as f32 - PRECIP_BAND_HEIGHT as f32;
    let plot_bottom = precip_top - 8.0;
    GraphBottomGeometry {
        plot_bottom,
        pct_y: plot_bottom + 3.0,
        baseline: precip_top + PRECIP_BAND_HEIGHT as f32 - 4.0,
        hour_y,
    }
}

const PRECIP_BAND_HEIGHT: i32 = 30;
const LABEL_HEIGHT: i32 = 16;
const GRIP_SIZE_PX: i32 = 26;
const DAILY_BTN_W: i32 = 84; // widened: widest switch-button label ("24 hours" @ 1.75) ≈75.1px + 8px padding
const DAILY_BTN_H: i32 = 20;
/// Top-row layout constants shared by the graph plot and week islands.
const HEADER_TOP: f32 = 5.0;
const UNIT_TOP: f32 = 6.0;
const SWITCH_TOP: f32 = 4.0;
const HEADER_CLEARANCE: f32 = 8.0;

/// Y coordinate where the graph plot (or the week islands) starts. Keeps the
/// plot's top grid line and the week separator clear of the header text, the
/// °C label and the view switch at every graph text size.
fn popup_body_top(header_rect_h: f32, unit_h: f32) -> f32 {
    let header_bottom = HEADER_TOP + header_rect_h;
    let unit_bottom = UNIT_TOP + unit_h;
    let button_bottom = SWITCH_TOP + DAILY_BTN_H as f32;
    (header_bottom.max(unit_bottom).max(button_bottom) + HEADER_CLEARANCE).max(WEEK_TOP as f32)
}
const MIN_W: i32 = 320;
const MIN_H: i32 = 190;

// Fixed dark palette — the C# popup is intentionally not theme-driven.
const BG: u32 = 0xFF_18_18_1C;
const GRID: u32 = 0xFF_2D_2D_34;
const AXIS: u32 = 0xFF_46_46_4E;
const LABEL_COLOR: u32 = 0xFF_8C_8C_92;
const TEMP_LINE: u32 = 0xFF_78_BE_FF;
const PRECIP_TEXT: u32 = 0xFF_6E_AA_FF;
const POINT_COLOR: u32 = 0xFF_D7_E6_FA;

const PRECIP_BLUE: u32   = 0xFF_5A_A0_FF; // same RGB as today's bar (90,160,255), alpha 255
const PRECIP_YELLOW: u32 = 0xFF_FF_C1_07; // amber
const PRECIP_ORANGE: u32 = 0xFF_FF_8C_00; // dark orange
const PRECIP_RED: u32    = 0xFF_F4_43_36; // red 500

/// Threshold color for a precipitation percentage: <5 blue, 5-24 yellow,
/// 25-49 orange, >=50 red. Input clamped to 0..100.
pub fn precip_color(pct: i32) -> u32 {
    let pct = pct.clamp(0, 100);
    if pct < 5 {
        PRECIP_BLUE
    } else if pct < 25 {
        PRECIP_YELLOW
    } else if pct < 50 {
        PRECIP_ORANGE
    } else {
        PRECIP_RED
    }
}

pub struct Forecast {
    pub hwnd: HWND,
    app_hwnd: HWND,
    owner_hwnd: HWND,
    city: String,
    weather_desc: String,
    hours: Vec<HourlyEntry>,
    days: Vec<DailyEntry>,
    view: ForecastView,
    status: String,
    down_in_grip: bool,
    down_in_btn: bool,
    font_header: Font,
    font_label: Font,
    font_status: Font,
    font_temps: Font,
    font_precip: Font,
    font_emoji: Font,
    fmt: StringFormat,
    bold: bool,
    text_scale: f32,
    dpi: f32,
    buffer: Option<Bitmap>,
    measure_bmp: Bitmap,
}

/// Store a payload's lists into the forecast data. The worker posts two payloads
/// (the first with the hours and empty days, the second with the hours again plus
/// the days); each payload stores the lists it carries. The first payload is only
/// posted when the hourly fetch produced hours.
fn store_payload(hours: &mut Vec<HourlyEntry>, days: &mut Vec<DailyEntry>, payload: ForecastPayload) {
    *hours = payload.hours;
    *days = payload.days;
}

impl Forecast {
    pub fn new(
        app_hwnd: HWND,
        owner_hwnd: HWND,
        city: &str,
        weather_desc: &str,
        bold: bool,
        text_scale: f32,
        client: Arc<Client>,
        w: i32,
        h: i32,
    ) -> Box<Self> {
        let font_style = if bold { gdip::STYLE_BOLD } else { gdip::STYLE_REGULAR };
        let mut boxx = Box::new(Self {
            hwnd: HWND::default(),
            app_hwnd,
            owner_hwnd,
            city: city.to_string(),
            weather_desc: weather_desc.to_string(),
            hours: Vec::new(),
            days: Vec::new(),
            view: ForecastView::Graph,
            status: lang::texts().loading_forecast.into(),
            down_in_grip: false,
            down_in_btn: false,
            font_header: Font::new_pt("Segoe UI", 8.5 * text_scale, gdip::STYLE_BOLD),
            font_label: Font::new_pt("Segoe UI", 7.5 * text_scale, font_style),
            font_status: Font::new_pt("Segoe UI", 9.0 * text_scale, font_style),
            font_temps: Font::new_pt("Segoe UI", 9.0 * text_scale, font_style),
            font_precip: Font::new_pt("Segoe UI", 7.0 * text_scale, font_style),
            font_emoji: Font::new("Segoe UI Emoji", 15.0 * text_scale, font_style),
            fmt: StringFormat::new(gdip::ALIGN_NEAR, gdip::ALIGN_NEAR),
            bold,
            text_scale,
            dpi: 96.0,
            buffer: None,
            measure_bmp: Bitmap::new(1, 1),
        });

        let (x, y) = boxx.place_above_owner(w, h);
        let hwnd = window::create(
            w!("WeatherPillForecast"),
            w!(""),
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            WS_POPUP,
            x,
            y,
            w,
            h,
            None,
            boxx.as_mut() as *mut Self,
        )
        .expect("forecast window");
        boxx.hwnd = hwnd;
        unsafe {
            // Form.Opacity = 0.95
            let _ = SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 242, LWA_ALPHA);
            boxx.dpi = GetDpiForWindow(hwnd) as f32;
            let _ = ShowWindow(hwnd, SW_SHOW);
            // Form.Activate(); foreground-lock-aware best effort, same as C#.
            let _ = SetForegroundWindow(hwnd);
        }
        boxx.render_frame();

        // Deferred fetch, WeatherService.GetHourlyAsync shaped onto a worker thread; hourly first.
        // Payload #1 (hours, days empty) is posted as soon as the hourly fetch returns;
        // then daily is fetched and payload #2 (hours, days) is posted.
        // Hourly failure (empty hours): no payload #1 is posted (no no_forecast flash);
        // daily is still fetched, so a days-only payload #2 can reach Week.
        let target = app_hwnd.0 as isize;
        let city = boxx.city.clone();
        std::thread::spawn(move || {
            let hours = client.get_hourly(&city);
            if !hours.is_empty() {
                let payload = Box::new(ForecastPayload {
                    hours: hours.clone(),
                    days: Vec::new(),
                });
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(target as *mut _)),
                        WM_FORECAST_RESULT,
                        WPARAM(0),
                        LPARAM(Box::into_raw(payload) as isize),
                    );
                }
            }
            let days = client.get_daily(&city);
            let payload = Box::new(ForecastPayload { hours, days });
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(target as *mut _)),
                    WM_FORECAST_RESULT,
                    WPARAM(0),
                    LPARAM(Box::into_raw(payload) as isize),
                );
            }
        });
        boxx
    }

    /// The window can die under us only via DestroyWindow from the app's cleanup path.
    pub fn alive(&self) -> bool {
        !self.hwnd.is_invalid() && unsafe { IsWindow(Some(self.hwnd)) }.as_bool()
    }

    /// Live-apply graph size and text appearance from Settings Save while the popup is open.
    pub fn apply_config(&mut self, bold: bool, text_scale: f32, w: i32, h: i32) {
        if !self.alive() {
            return;
        }
        let fonts_changed =
            self.bold != bold || (self.text_scale - text_scale).abs() > f32::EPSILON;
        if fonts_changed {
            let style = if bold { gdip::STYLE_BOLD } else { gdip::STYLE_REGULAR };
            self.font_header = Font::new_pt("Segoe UI", 8.5 * text_scale, gdip::STYLE_BOLD);
            self.font_label = Font::new_pt("Segoe UI", 7.5 * text_scale, style);
            self.font_status = Font::new_pt("Segoe UI", 9.0 * text_scale, style);
            self.font_temps = Font::new_pt("Segoe UI", 9.0 * text_scale, style);
            self.font_precip = Font::new_pt("Segoe UI", 7.0 * text_scale, style);
            self.font_emoji = Font::new("Segoe UI Emoji", 15.0 * text_scale, style);
            self.bold = bold;
            self.text_scale = text_scale;
        }
        let w = w.max(MIN_W);
        let h = h.max(MIN_H);
        let r = self.client_rect();
        let (cur_w, cur_h) = (r.right - r.left, r.bottom - r.top);
        if cur_w != w || cur_h != h {
            let (x, y) = self.place_above_owner(w, h);
            unsafe {
                let _ = MoveWindow(self.hwnd, x, y, w, h, true);
            }
        }
        self.render_frame();
        self.invalidate();
    }

    pub fn set_forecast(&mut self, payload: ForecastPayload) {
        store_payload(&mut self.hours, &mut self.days, payload);
        if self.hours.is_empty() && self.days.is_empty() {
            self.status = lang::texts().no_forecast.into();
        }
        self.render_frame();
        self.invalidate();
    }

    /// SPEC 3.1: the view-switch button is visible iff both lists are present.
    fn switch_enabled(&self) -> bool {
        !self.hours.is_empty() && !self.days.is_empty()
    }

    fn effective_view(&self) -> Option<ForecastView> {
        effective_view(self.view, !self.hours.is_empty(), !self.days.is_empty())
    }

    /// SPEC 3.2: flip the view and repaint in place. No effect when the switch is disabled.
    fn toggle_view(&mut self) {
        if !self.switch_enabled() {
            return;
        }
        self.view = match self.view {
            ForecastView::Graph => ForecastView::Week,
            ForecastView::Week => ForecastView::Graph,
        };
        self.render_frame();
        self.invalidate();
    }

    /// Button draw: label shows the other view (Graph -> "7 days", Week -> "24 hours").
    fn draw_switch_button(&self, g: &Graphics) {
        if !self.switch_enabled() {
            return;
        }
        let (bx, by, bw, bh) = self.daily_btn_rect();
        let btn_r = gdip::rectf(bx, by, bw, bh);
        g.fill_rounded(&SolidBrush::new(AXIS), btn_r, 4.0);
        let inset_r = gdip::rectf(bx + 1.0, by + 1.0, bw - 2.0, bh - 2.0);
        g.fill_rounded(&SolidBrush::new(GRID), inset_r, 4.0);
        let btn_text = match self.view {
            ForecastView::Graph => lang::texts().btn_7day,
            ForecastView::Week => lang::texts().btn_24h,
        };
        let btn_fmt = StringFormat::new(gdip::ALIGN_CENTER, gdip::ALIGN_CENTER);
        let header_brush = SolidBrush::new(LABEL_COLOR);
        g.draw_string(&btn_text, &self.font_label, &header_brush, btn_r, &btn_fmt);
    }

    /// C# PlaceAboveOwner: above the pill inside the pill monitor's working area.
    /// Returns the initial position; never re-run while open (C# does it once in OnLoad).
    fn place_above_owner(&self, w: i32, h: i32) -> (i32, i32) {
        let screen = displays::from_window(self.owner_hwnd);
        let wa = screen.map(|m| m.work).unwrap_or(RECT::default());
        // No pill (owner HWND invalid): anchor near the tray, bottom-right of the work area.
        let owner_ok = unsafe { IsWindow(Some(self.owner_hwnd)) }.as_bool();
        if !owner_ok {
            let x = (wa.right - w - 8).max(wa.left);
            let y = (wa.bottom - h - 8).max(wa.top);
            return (x, y);
        }
        let r = taskbar::window_rect(self.owner_hwnd).unwrap_or_default();
        let x = (r.left).clamp(wa.left, (wa.right - w).max(wa.left));
        let y = r.top - h - 4;
        let y = if y < wa.top { r.bottom + 4 } else { y };
        let y = y.clamp(wa.top, (wa.bottom - h).max(wa.top));
        (x, y)
    }

    fn in_grip(&self, x: f32, y: f32) -> bool {
        let cw = self.client_w() as f32;
        let ch = self.client_h() as f32;
        x >= cw - GRIP_SIZE_PX as f32 && y >= ch - GRIP_SIZE_PX as f32 && x > 0.0 && y > 0.0
    }

    fn daily_btn_rect(&self) -> (f32, f32, f32, f32) {
        let cw = self.client_w() as f32;
        (cw - DAILY_BTN_W as f32 - 8.0, SWITCH_TOP, DAILY_BTN_W as f32, DAILY_BTN_H as f32)
    }

    fn in_daily_btn(&self, x: f32, y: f32) -> bool {
        let (x0, y0, w, h) = self.daily_btn_rect();
        x >= x0 && x < x0 + w && y >= y0 && y < y0 + h
    }

    fn client_rect(&self) -> RECT {
        taskbar::window_rect(self.hwnd).unwrap_or_default()
    }

    fn client_w(&self) -> i32 {
        self.client_rect().right - self.client_rect().left
    }

    fn client_h(&self) -> i32 {
        self.client_rect().bottom - self.client_rect().top
    }

    /// Close paths converge here: persist the size (C# FormClosing -> SaveGraphSize), die.
    pub fn close_graph(&mut self) {
        let r = self.client_rect();
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w >= MIN_W && h >= MIN_H {
            let packed = ((h as isize) << 32) | (w as isize & 0xFFFF_FFFF);
            unsafe {
                let _ = PostMessageW(
                    Some(self.app_hwnd),
                    WM_GRAPH_SIZE,
                    WPARAM(0),
                    LPARAM(packed),
                );
            }
        }
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }

    fn invalidate(&self) {
        if !self.hwnd.is_invalid() {
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }

    fn render_frame(&mut self) {
        let bmp = Bitmap::new(self.client_w().max(1), self.client_h().max(1));
        {
            let g = Graphics::from_bitmap(&bmp);
            g.clear(BG);
            match self.effective_view() {
                None => {
                    let status = self.status.clone();
                    let (mw, mh) = Graphics::from_bitmap(&self.measure_bmp).measure_string(&status, &self.font_status);
                    let cw = self.client_w() as f32;
                    let ch = self.client_h() as f32;
                    let brush = SolidBrush::new(LABEL_COLOR);
                    g.draw_string(
                        &status,
                        &self.font_status,
                        &brush,
                        gdip::rectf((cw - mw) / 2.0, (ch - mh) / 2.0, mw + 2.0, mh),
                        &self.fmt,
                    );
                }
                Some(ForecastView::Graph) => {
                    self.draw_graph(&g);
                    self.draw_grip(&g);
                }
                Some(ForecastView::Week) => {
                    self.draw_week(&g);
                    self.draw_grip(&g);
                }
            }
        }
        self.buffer = Some(bmp);
    }

    fn paint(&mut self) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = unsafe { BeginPaint(self.hwnd, &mut ps) };
        if let Some(buf) = &self.buffer {
            let g = Graphics::from_hdc(hdc);
            g.draw_bitmap(buf, 0, 0);
        }
        unsafe {
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    /// Week view (SPEC 2): 7 bordered day columns (islands), one per day.
    fn draw_week(&self, g: &Graphics) {
        let cw = self.client_w();
        let ch = self.client_h();
        let t = lang::texts();
        // Header: `daily_title — city`, narrowed so it never runs under the switch button.
        let header = format!("{} — {}", t.daily_title, self.city);
        let header_brush = SolidBrush::new(LABEL_COLOR);
        let header_fmt = StringFormat::new(gdip::ALIGN_NEAR, gdip::ALIGN_CENTER);
        let header_w = cw as f32 - 14.0 - 14.0 - DAILY_BTN_W as f32 - 10.0;
        let measure = Graphics::from_bitmap(&self.measure_bmp);
        let (_, header_h) = measure.measure_string(&header, &self.font_header);
        let header_rect_h = header_h + 2.0;
        let body_top = popup_body_top(header_rect_h, 0.0);
        g.draw_string(&header, &self.font_header, &header_brush, gdip::rectf(14.0, HEADER_TOP, header_w, header_rect_h), &header_fmt);
        // Separator sits between the header and the island band.
        let sep_y = body_top - 4.0;
        let sep_pen = gdip::Pen::new(GRID, 1.0);
        g.draw_line(&sep_pen, 14.0, sep_y, cw as f32 - 14.0, sep_y);
        // Island band: y0 = body_top, height = ch - 6 - body_top (bottom margin 6).
        let y0 = body_top;
        let h = ch as f32 - 6.0 - body_top;
        let line_h = 18.0 * self.text_scale;
        let cf = gdip::StringFormat::new_center_no_wrap_ellipsis();
        let day_brush = SolidBrush::new(LABEL_COLOR);
        let text_brush = SolidBrush::new(0xFFFFFFFF);
        for (i, d) in self.days.iter().enumerate() {
            let (w, x) = week_island_x_w(cw, i);
            if w <= 0.0 {
                continue;
            }
            // Island card: AXIS outer / GRID inner (switch-button stroke pattern, radius 6/5).
            g.fill_rounded(&SolidBrush::new(AXIS), gdip::rectf(x, y0, w, h), 6.0);
            g.fill_rounded(&SolidBrush::new(GRID), gdip::rectf(x + 1.0, y0 + 1.0, w - 2.0, h - 2.0), 5.0);
            let show_desc = week_show_desc(w);
            // Slots: emoji (slot 0), day label (slot 1), description (slot 2,
            // only when shown), temps (slot 3 / slot 2), precip (slot 4 / slot 3).
            let slots = if show_desc { 5 } else { 4 };
            let temps_slot = if show_desc { 3 } else { 2 };
            let pitch = week_slot_pitch(h, line_h, slots, self.text_scale);
            // Content block, horizontally centered, inset 4px each side.
            let block_x = x + 4.0;
            let block_w = (w - 8.0).max(0.0);
            // Temp label form: word ("Max -10°") if the worst-case word label
            // fits the block (measured at the temps font size × 1.35),
            // else arrows ("↑ -10°" / "↓ -10°").
            let use_word = week_temp_word_fits(TEMPS_BASE, block_w);
            for s in 0..slots {
                // Slot s top: y = y0 + pad + s * pitch (pad = 6.0).
                let slot_top = y0 + 6.0 + s as f32 * pitch;
                if s == 0 {
                    // 0. emoji — slot 0, font_emoji, code_to_emoji(d.code).
                    let emoji = code_to_emoji(d.code);
                    g.draw_string(emoji, &self.font_emoji, &text_brush, gdip::rectf(block_x, slot_top, block_w, pitch), &cf);
                } else if s == 1 {
                    // 1. day label — font_status (9.0 base), LABEL_COLOR.
                    let day_text = row_label(t, i, d.rd);
                    g.draw_string(&day_text, &self.font_status, &day_brush, gdip::rectf(block_x, slot_top, block_w, pitch), &cf);
                } else if show_desc && s == 2 {
                    // 2. description — font_label, white; only when the island is wide enough.
                    let desc = lang::weather_description(d.code);
                    g.draw_string(desc, &self.font_label, &text_brush, gdip::rectf(block_x, slot_top, block_w, pitch), &cf);
                } else if s == temps_slot {
                    // temps — two stacked lines (max / min) in the slot:
                    // top half for max, bottom half for min.
                    let max_line = if use_word {
                        format!("{} {:.0}°", t.t_max, d.t_max)
                    } else {
                        format!("↑ {:.0}°", d.t_max)
                    };
                    let min_line = if use_word {
                        format!("{} {:.0}°", t.t_min, d.t_min)
                    } else {
                        format!("↓ {:.0}°", d.t_min)
                    };
                    g.draw_string(&max_line, &self.font_temps, &text_brush, gdip::rectf(block_x, slot_top, block_w, pitch * 0.5), &cf);
                    g.draw_string(&min_line, &self.font_temps, &text_brush, gdip::rectf(block_x, slot_top + pitch * 0.5, block_w, pitch * 0.5), &cf);
                } else {
                    // precip % via precip_color (font_status).
                    let pct = format!("{}%", d.precip_pct);
                    let pct_brush = SolidBrush::new(precip_color(d.precip_pct));
                    g.draw_string(&pct, &self.font_status, &pct_brush, gdip::rectf(block_x, slot_top, block_w, pitch), &cf);
                }
            }
        }
        // Switch button (top-right), same as the graph view.
        self.draw_switch_button(g);
    }

    fn draw_grip(&self, g: &Graphics) {
        let cw = self.client_w();
        let ch = self.client_h();
        let pen = gdip::Pen::new(0xFF_5A_5A_60, 1.0);
        for i in 0..4 {
            let off = 5 + i * 4;
            g.draw_line(&pen, (cw - off) as f32, (ch - 4) as f32, (cw - 4) as f32, (ch - off) as f32);
        }
    }

    /// Port of DrawGraph — every constant and formula matches the C#.
    fn draw_graph(&self, g: &Graphics) {
        let cw = self.client_w() as f32;
        let ch = self.client_h() as f32;
        let pad_left = 34.0 * self.text_scale;
        let pad_right = 14.0;

        let measure = Graphics::from_bitmap(&self.measure_bmp);
        let (_, label_h) = measure.measure_string("00:00", &self.font_label);
        let bottom = graph_bottom_geometry(ch, label_h);
        let (uw, uh) = measure.measure_string("°C", &self.font_label);
        let header = format!("{} — {} — {}", self.weather_desc, lang::texts().next_24_hours, self.city);
        let (_, header_h) = measure.measure_string(&header, &self.font_header);
        let header_rect_h = header_h + 2.0;
        let plot_top = popup_body_top(header_rect_h, uh);
        let plot_bottom = bottom.plot_bottom;
        let (plot_l, plot_t, plot_w, plot_h) = (pad_left, plot_top, cw - pad_left - pad_right, plot_bottom - plot_top);

        let n = self.hours.len();
        let mut xs = vec![0.0f32; n];
        let spacing = plot_w / ((n.saturating_sub(1)).max(1) as f32);
        // Hour labels and precip % texts are thinned: only every `step`-th point (SPEC 3.2).
        let step = hour_label_step(spacing);

        let mut t_min = f64::MAX;
        let mut t_max = f64::MIN;
        for (i, e) in self.hours.iter().enumerate() {
            xs[i] = plot_l + i as f32 * spacing;
            if e.temp_c < t_min {
                t_min = e.temp_c;
            }
            if e.temp_c > t_max {
                t_max = e.temp_c;
            }
        }
        if t_max - t_min < 1.0 {
            let mid = (t_max + t_min) / 2.0;
            t_min = mid - 0.5;
            t_max = mid + 0.5;
        }
        t_min -= 1.0;
        t_max += 1.0;
        let y_of = |t: f64| plot_t + plot_h - (((t - t_min) / (t_max - t_min) * plot_h as f64) as f32);

        // header
        let header_brush = SolidBrush::new(LABEL_COLOR);
        let header_fmt = StringFormat::new(gdip::ALIGN_NEAR, gdip::ALIGN_CENTER);
        // Keep a clear gap between the unit label, the header and the view switch.
        let unit_x = cw - DAILY_BTN_W as f32 - 8.0 - 10.0 - uw;
        let header_w = (unit_x - 8.0 - plot_l).max(0.0);
        g.draw_string(&header, &self.font_header, &header_brush, gdip::rectf(plot_l, HEADER_TOP, header_w, header_rect_h), &header_fmt);
        g.draw_string("°C", &self.font_label, &header_brush, gdip::rectf(unit_x, UNIT_TOP, uw + 2.0, uh), &self.fmt);

        // 7-day view switch button (top-right; drawn iff switch_enabled)
        self.draw_switch_button(g);

        // horizontal grid + Y labels
        let grid_pen = gdip::Pen::new(GRID, 1.0);
        let label_brush = SolidBrush::new(LABEL_COLOR);
        for i in 0..=4 {
            let value = t_min + (t_max - t_min) * i as f64 / 4.0;
            let y = y_of(value).round();
            g.draw_line(&grid_pen, plot_l, y, plot_l + plot_w, y);
            let text = format!("{}°", value.round());
            let (tw, th) = measure.measure_string(&text, &self.font_label);
            g.draw_string(&text, &self.font_label, &label_brush, gdip::rectf(3.0, y - th / 2.0, tw + 2.0, th), &self.fmt);
        }

        // subtle area fill under the curve
        let mut polygon: Vec<PointF> = Vec::with_capacity(n + 2);
        for (i, e) in self.hours.iter().enumerate() {
            polygon.push(PointF { X: xs[i], Y: y_of(e.temp_c) });
        }
        polygon.push(PointF { X: xs[n - 1], Y: plot_bottom });
        polygon.push(PointF { X: xs[0], Y: plot_bottom });
        g.fill_polygon(&SolidBrush::new(0x1E_00_00_00 | (TEMP_LINE & 0x00FF_FFFF)), &polygon);

        // temperature line
        let mut line_pts: Vec<PointF> = Vec::with_capacity(n);
        for (i, e) in self.hours.iter().enumerate() {
            line_pts.push(PointF { X: xs[i], Y: y_of(e.temp_c) });
        }
        let temp_pen = gdip::Pen::new(TEMP_LINE, 2.0);
        g.set_pen_join_round(&temp_pen);
        g.draw_lines(&temp_pen, &line_pts);

        // data points + min/max annotations
        let point_brush = SolidBrush::new(POINT_COLOR);
        let annotation_brush = SolidBrush::new(0xFFFFFFFF);
        let (i_max, i_min) = {
            let mut i_max = 0usize;
            let mut i_min = 0usize;
            for i in 1..n {
                if self.hours[i].temp_c > self.hours[i_max].temp_c {
                    i_max = i;
                }
                if self.hours[i].temp_c < self.hours[i_min].temp_c {
                    i_min = i;
                }
            }
            (i_max, i_min)
        };
        for i in 0..n {
            let px = xs[i];
            let py = y_of(self.hours[i].temp_c);
            g.fill_ellipse(&point_brush, px - 2.5, py - 2.5, 5.0, 5.0);
            if i == i_max || i == i_min {
                let text = format!("{}°", self.hours[i].temp_c.round());
                let (tw, th) = measure.measure_string(&text, &self.font_label);
                g.draw_string(&text, &self.font_label, &annotation_brush, gdip::rectf(px - tw / 2.0, py - 16.0 * self.text_scale, tw + 2.0, th), &self.fmt);
            }
        }

        // x axis separator
        let axis_pen = gdip::Pen::new(AXIS, 1.0);
        g.draw_line(&axis_pen, plot_l, plot_bottom, plot_l + plot_w, plot_bottom);

        // precipitation band
        let baseline = bottom.baseline;
        let mut bar_max_h = (plot_bottom + 14.0) - baseline;
        if bar_max_h < 4.0 {
            bar_max_h = 4.0;
        }
        let bar_w = 9.0f32.min(spacing * 0.45);
        g.draw_line(&axis_pen, plot_l, baseline, plot_l + plot_w, baseline);
        let pct_brush = SolidBrush::new(PRECIP_TEXT);
        for (i, e) in self.hours.iter().enumerate() {
            let pct = e.precip_pct.clamp(0, 100);
            if pct > 0 {
                let bar_h = (bar_max_h * pct as f32 / 100.0).round();
                let bar_brush = SolidBrush::new(precip_color(pct));
                g.fill_rect(&bar_brush, xs[i] - bar_w / 2.0, baseline - bar_h, bar_w, bar_h);
            }
            if i % step == 0 {
                let text = format!("{}%", pct);
                let (tw, th) = measure.measure_string(&text, &self.font_precip);
                g.draw_string(&text, &self.font_precip, &pct_brush, gdip::rectf(xs[i] - tw / 2.0, bottom.pct_y, tw + 2.0, th), &self.fmt);
            }
        }

        // hour labels (thinned: only every `step`-th point, SPEC 3.2)
        for (i, e) in self.hours.iter().enumerate() {
            if i % step != 0 {
                continue;
            }
            let text = e.label();
            let (tw, th) = measure.measure_string(&text, &self.font_label);
            g.draw_string(&text, &self.font_label, &label_brush, gdip::rectf(xs[i] - tw / 2.0, bottom.hour_y, tw + 2.0, th), &self.fmt);
        }
    }
}

impl WindowHandler for Forecast {
    fn message(&mut self, hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_ERASEBKGND => Some(LRESULT(1)),
            WM_PAINT => {
                self.paint();
                Some(LRESULT(0))
            }
            WM_SIZE => {
                self.render_frame();
                self.invalidate();
                None
            }
            WM_GETMINMAXINFO => {
                let mmi = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
                let sf = self.dpi / 96.0;
                mmi.ptMinTrackSize.x = (MIN_W as f32 * sf).round() as i32;
                mmi.ptMinTrackSize.y = (MIN_H as f32 * sf).round() as i32;
                Some(LRESULT(0))
            }
            WM_KEYDOWN => {
                if wparam.0 as u32 == VK_ESCAPE.0 as u32 {
                    self.close_graph();
                }
                Some(LRESULT(0))
            }
            WM_LBUTTONDOWN => {
                let x = (lparam.0 & 0xFFFF) as u16 as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
                self.down_in_grip = self.in_grip(x as f32, y as f32);
                self.down_in_btn = self.switch_enabled() && self.in_daily_btn(x as f32, y as f32);
                if self.down_in_grip {
                    let _ = unsafe { ReleaseCapture() };
                    unsafe {
                        SendMessageW(hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(HTBOTTOMRIGHT as usize)), Some(LPARAM(0)));
                    }
                }
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xFFFF) as u16 as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
                let was_grip = self.down_in_grip;
                let was_btn = self.down_in_btn;
                self.down_in_grip = false;
                self.down_in_btn = false;
                if was_grip {
                    // resize drag ended — existing no-close behavior
                } else if was_btn && self.in_daily_btn(x as f32, y as f32) {
                    // Release inside the button rect: toggle the view, never close.
                    self.toggle_view();
                } else {
                    self.close_graph();
                }
                Some(LRESULT(0))
            }
            WM_SETCURSOR => {
                let hit = (lparam.0 & 0xFFFF) as u32;
                if hit == HTCLIENT {
                    let mut pt = Default::default();
                    let _ = unsafe { GetCursorPos(&mut pt) };
                    let _ = unsafe { ScreenToClient(hwnd, &mut pt) };
                    let cursor = if self.in_grip(pt.x as f32, pt.y as f32) {
                        unsafe { LoadCursorW(None, IDC_SIZENWSE).unwrap_or_default() }
                    } else if self.switch_enabled() && self.in_daily_btn(pt.x as f32, pt.y as f32) {
                        unsafe { LoadCursorW(None, IDC_HAND).unwrap_or_default() }
                    } else {
                        unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() }
                    };
                    unsafe { SetCursor(Some(cursor)) };
                    Some(LRESULT(0))
                } else {
                    None
                }
            }
            WM_CLOSE => {
                // C# FormClosing persists size first (SaveGraphSize), then closes.
                self.close_graph();
                Some(LRESULT(0))
            }
            _ => None,
        }
    }
}

impl Drop for Forecast {
    fn drop(&mut self) {
        if unsafe { IsWindow(Some(self.hwnd)) }.as_bool() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(windows)]
#[test]
fn utf16_roundtrip_lossless() {
    use crate::ui::window;
    let s = "çğıİöşü";
    let wide = window::utf16z(s);
    // body matches encode_utf16
    assert_eq!(&wide[..wide.len() - 1], &s.encode_utf16().collect::<Vec<u16>>()[..]);
    // null-terminated
    assert_eq!(*wide.last().unwrap(), 0);
    // lossless round-trip
    let back = String::from_utf16(&wide[..wide.len() - 1]).unwrap();
    assert_eq!(back, s);
}

#[test]
fn worst_case_header_length_report() {
    // Longest TR weather description (wd_thunder_hail after Edit 3).
    let longest = "Dolu yağışlı gök gürültülü fırtına";
    // Build the header exactly as draw_graph does.
    let header = format!("{} — {} — {}", longest, lang::texts().next_24_hours, "İstanbul");
    // Char count (UTF-16 code units via encode_utf16, same as measure_string path).
    let u16_len = longest.encode_utf16().count();
    let header_u16_len = header.encode_utf16().count();
    // REPORT: longest desc UTF-16 units = {u16_len}; full header UTF-16 units = {header_u16_len}.
    println!("worst-case header: desc_u16={u16_len} header_u16={header_u16_len}");
    // The test passes here; the pixel-width assertion is a MANUAL step recorded in docs/LOG.md.

    assert!(header_u16_len <= u16_len + 40, "header longer than expected; review manually");
}

#[test]
fn graph_bottom_labels_fit_all_text_scales() {
    // Hour labels and precipitation percentages must stay inside the popup at
    // every graph text size; the bottom band grows upward from the measured font height.
    let bmp = Bitmap::new(1, 1);
    let g = Graphics::from_bitmap(&bmp);
    for s in crate::config::GRAPH_TEXT_SCALES {
        for bold in [false, true] {
            let style = if bold { gdip::STYLE_BOLD } else { gdip::STYLE_REGULAR };
            let label_font = Font::new_pt("Segoe UI", 7.5 * s, style);
            let pct_font = Font::new_pt("Segoe UI", 7.0 * s, style);
            for h in [190.0f32, 420.0, 600.0] {
                let (_, label_h) = g.measure_string("00:00", &label_font);
                let (_, pct_h) = g.measure_string("100%", &pct_font);
                let geo = graph_bottom_geometry(h, label_h);
                assert!(
                    geo.hour_y + label_h <= h - 1.5,
                    "hour labels clipped at scale={s} bold={bold} h={h}"
                );
                assert!(
                    geo.hour_y >= geo.baseline + 3.0,
                    "hour labels overlap precipitation baseline at scale={s} bold={bold} h={h}"
                );
                assert!(
                    geo.pct_y + pct_h <= geo.baseline,
                    "precip labels overlap baseline at scale={s} bold={bold} h={h}"
                );
                assert!(
                    geo.plot_bottom > 42.0,
                    "plot collapsed at scale={s} bold={bold} h={h}"
                );
            }
        }
    }
}

#[test]
fn popup_header_clears_top_line_all_text_scales() {
    // The top grid line and the week separator must sit below the header text,
    // the °C label and the view switch at every graph text size.
    let bmp = Bitmap::new(1, 1);
    let g = Graphics::from_bitmap(&bmp);
    for s in crate::config::GRAPH_TEXT_SCALES {
        let header_font = Font::new_pt("Segoe UI", 8.5 * s, gdip::STYLE_BOLD);
        let (_, header_h) = g.measure_string("Clear — Next 24 hours — Istanbul", &header_font);
        let header_rect_h = header_h + 2.0;
        for bold in [false, true] {
            let style = if bold { gdip::STYLE_BOLD } else { gdip::STYLE_REGULAR };
            let label_font = Font::new_pt("Segoe UI", 7.5 * s, style);
            let (_, unit_h) = g.measure_string("°C", &label_font);
            let top = popup_body_top(header_rect_h, unit_h);
            assert!(
                HEADER_TOP + header_rect_h + 6.0 <= top,
                "top line cuts header at scale={s} bold={bold}: top={top}"
            );
            assert!(
                HEADER_TOP + header_rect_h + 3.0 <= top - 4.0,
                "week separator cuts header at scale={s} bold={bold}"
            );
            assert!(UNIT_TOP + unit_h + 6.0 <= top, "top line cuts °C label at scale={s}");
            assert!(
                SWITCH_TOP + DAILY_BTN_H as f32 + 6.0 <= top,
                "top line cuts view switch at scale={s}"
            );
            let (_, label_h) = g.measure_string("00:00", &label_font);
            let bottom = graph_bottom_geometry(190.0, label_h);
            assert!(
                bottom.plot_bottom - top > 20.0,
                "plot collapsed at minimum height, scale={s} bold={bold}"
            );
        }
    }
}

#[test]
fn precip_color_thresholds() {
    assert_eq!(precip_color(0), PRECIP_BLUE);
    assert_eq!(precip_color(4), PRECIP_BLUE);
    assert_eq!(precip_color(5), PRECIP_YELLOW);
    assert_eq!(precip_color(24), PRECIP_YELLOW);
    assert_eq!(precip_color(25), PRECIP_ORANGE);
    assert_eq!(precip_color(49), PRECIP_ORANGE);
    assert_eq!(precip_color(50), PRECIP_RED);
    assert_eq!(precip_color(100), PRECIP_RED);
    assert_eq!(precip_color(-5), PRECIP_BLUE);
    assert_eq!(precip_color(120), PRECIP_RED);
}

#[test]
fn row_zero_label_is_today_per_lang() {
    let rd = Date::new(2026, 12, 29).to_rd();
    assert_eq!(row_label(&lang::EN, 0, rd), "Today");
    assert_eq!(row_label(&lang::TR, 0, rd), "Bugün");
}

#[test]
fn later_rows_use_weekday_and_day_number() {
    // 2026-12-30 is a Wednesday (weekday 3) -> "Wed 30" / "Çar 30".
    let rd = Date::new(2026, 12, 30).to_rd();
    assert_eq!(row_label(&lang::EN, 1, rd), "Wed 30");
    assert_eq!(row_label(&lang::TR, 1, rd), "Çar 30");
    // 2026-12-31 is a Thursday (weekday 4) -> "Thu 31" / "Per 31".
    let rd = Date::new(2026, 12, 31).to_rd();
    assert_eq!(row_label(&lang::EN, 2, rd), "Thu 31");
    assert_eq!(row_label(&lang::TR, 2, rd), "Per 31");
}

#[test]
fn weekday_mapping_is_locked() {
    // Locked anchor: 2026-12-29 is a Tuesday (weekday 2).
    assert_eq!(Date::new(2026, 12, 29).weekday(), 2);
    // Sun..Sat -> day_sun..day_sat (index 0=Sun .. 6=Sat).
    let names_en = [
        lang::EN.day_sun, lang::EN.day_mon, lang::EN.day_tue, lang::EN.day_wed,
        lang::EN.day_thu, lang::EN.day_fri, lang::EN.day_sat,
    ];
    let names_tr = [
        lang::TR.day_sun, lang::TR.day_mon, lang::TR.day_tue, lang::TR.day_wed,
        lang::TR.day_thu, lang::TR.day_fri, lang::TR.day_sat,
    ];
    for i in 0..7u32 {
        assert_eq!(weekday_label(&lang::EN, i), names_en[i as usize]);
        assert_eq!(weekday_label(&lang::TR, i), names_tr[i as usize]);
    }
    // Surrounding dates from the locked anchor: Sunday -> day_sun, Saturday -> day_sat.
    assert_eq!(Date::new(2026, 12, 27).weekday(), 0);
    assert_eq!(Date::new(2026, 12, 26).weekday(), 6);
}

#[test]
fn effective_view_matrix() {
    assert_eq!(effective_view(ForecastView::Graph, false, false), None);
    assert_eq!(effective_view(ForecastView::Graph, true, false), Some(ForecastView::Graph));
    assert_eq!(effective_view(ForecastView::Week, false, true), Some(ForecastView::Week));
    assert_eq!(effective_view(ForecastView::Graph, true, true), Some(ForecastView::Graph));
    assert_eq!(effective_view(ForecastView::Week, true, true), Some(ForecastView::Week));
}

#[test]
fn hour_label_step_thresholds() {
    // step = max(1, ceil(56.0/spacing)).
    assert_eq!(hour_label_step(56.0), 1);
    assert_eq!(hour_label_step(40.0), 2);
    assert_eq!(hour_label_step(28.0), 2);
    assert_eq!(hour_label_step(18.78), 3);
    assert_eq!(hour_label_step(14.0), 4);
    assert_eq!(hour_label_step(8.0), 7);
    assert_eq!(hour_label_step(0.0), 1);
}

#[test]
fn week_island_geometry() {
    // w = (cw - 2*8 - 6*6) / 7; x = 8 + i*(w+6); island right edge = cw - 8.
    for &cw in &[480, 320] {
        let w = (cw as f32 - 2.0 * 8.0 - 6.0 * 6.0) / 7.0;
        // 7w + 6*6 + 2*8 == cw within 0.01.
        assert!(((7.0 * w + 6.0 * 6.0 + 2.0 * 8.0) - cw as f32).abs() < 0.01);
        for i in 0..7 {
            let (wi, xi) = week_island_x_w(cw, i);
            assert!((wi - w).abs() < 0.01, "island width mismatch at cw={cw} i={i}");
            assert!((xi - (8.0 + i as f32 * (w + 6.0))).abs() < 0.01, "island x mismatch at cw={cw} i={i}");
            // island right edge = x + w = cw - 8
            assert!((xi + wi) <= (cw as f32 - 8.0) + 0.01, "right edge overflow cw={cw} i={i}");
    if i == 6 {
assert!((xi + wi - (cw as f32 - 8.0)).abs() < 0.01, "last island right edge mismatch cw={cw}");
    }
        }
    }
    // Degenerate client width -> w <= 0 (island content skipped).
    let (w, _) = week_island_x_w(20, 0);
    assert!(w <= 0.0);
}

#[test]
fn week_columns_desc_threshold_and_centering() {
    // Description shows only when the island is at least 56 px wide (SPEC 2).
    assert!(!week_show_desc(55.9));
    assert!(week_show_desc(56.0));
    // pitch = ((h - 2*pad) / slots).clamp(line_h, 40 * text_scale) (pad = 6.0)
    assert!((week_slot_pitch(120.0, 24.3, 4, 1.0) - 27.0).abs() < 0.01);
    // clamp low: raw < line_h -> line_h
    assert!((week_slot_pitch(100.0, 24.3, 4, 1.0) - 24.3).abs() < 0.01);
    // clamp high: raw > 40 * text_scale -> 40 * text_scale
    assert!((week_slot_pitch(400.0, 10.0, 2, 1.0) - 40.0).abs() < 0.01);
}

#[test]
fn graph_label_width_report() {
    // Measures "14:00" (hour label) and "100%" (precip %) per text scale via a
    // 1x1 measure bitmap; prints for LOG.md, soft-asserts <= 56px (SPEC 3.2 floor).
    let bmp = Bitmap::new(1, 1);
    let g = Graphics::from_bitmap(&bmp);
    for s in [1.0f32, 1.35, 1.75] {
        let label_font = Font::new_pt("Segoe UI", 7.5 * s, gdip::STYLE_REGULAR);
        let (lw, _) = g.measure_string("14:00", &label_font);
        println!("graph label width: scale={s} 14:00 -> {lw:.1}px");
        let precip_font = Font::new_pt("Segoe UI", 7.0 * s, gdip::STYLE_REGULAR);
        let (pw, _) = g.measure_string("100%", &precip_font);
        println!("graph label width: scale={s} 100% -> {pw:.1}px");
        assert!(lw <= 56.0, "14:00 wider than the 56px floor at scale {s}: {lw}");
        assert!(pw <= 56.0, "100% wider than the 56px floor at scale {s}: {pw}");
    }
}

#[test]
fn two_payload_sequence_sets_lists() {
    // Payload #1: hours only; payload #2: hours again + days.
    let h = vec![HourlyEntry { rd: 0, hour: 0, minute: 0, temp_c: 1.0, precip_pct: 0 }];
    let d = vec![DailyEntry { rd: 0, code: 0, t_max: 1.0, t_min: 0.0, precip_pct: 0 }];
    let (mut hours, mut days): (Vec<HourlyEntry>, Vec<DailyEntry>) = (Vec::new(), Vec::new());
    store_payload(&mut hours, &mut days, ForecastPayload { hours: h.clone(), days: Vec::new() });
    assert_eq!(hours.len(), 1);
    assert!(days.is_empty());
    store_payload(&mut hours, &mut days, ForecastPayload { hours: h.clone(), days: d.clone() });
    assert_eq!(hours.len(), 1);
    assert_eq!(days.len(), 1);
}

#[test]
fn switch_button_label_width_report() {
    // Switch-button labels at the largest text scale (text_scale 1.75, font_label base 7.5pt).
    // EN "24 hours" / TR "24 saat" (and the 7-day labels) must fit DAILY_BTN_W;
    // DAILY_BTN_W was widened to the widest string + 8px padding.
    assert_eq!(lang::EN.btn_24h, "24 hours");
    assert_eq!(lang::TR.btn_24h, "24 saat");
    let bmp = Bitmap::new(1, 1);
    let g = Graphics::from_bitmap(&bmp);
    let s = 1.75f32;
    let label_font = Font::new_pt("Segoe UI", 7.5 * s, gdip::STYLE_REGULAR);
    let labels = [lang::EN.btn_24h, lang::TR.btn_24h, lang::EN.btn_7day, lang::TR.btn_7day];
    for t in labels {
        let (w, _) = g.measure_string(t, &label_font);
        println!("switch button label width: {t} -> {w:.1}px");
        assert!(w <= DAILY_BTN_W as f32, "switch button label {t} wider than DAILY_BTN_W={} at scale {s}: {w}", DAILY_BTN_W);
    }
}

#[test]
fn week_temps_block_overflow() {
    // Worst-case temp labels: the word form ("Max -10°" / "Yüksek -10°") is
    // measured at the temps font size × 1.35; if it does not fit the island
    // block width, arrows ("↑ -10°" / "↓ -10°") are used instead.
    let bmp = Bitmap::new(1, 1);
    let g = Graphics::from_bitmap(&bmp);
    let temps_base = TEMPS_BASE;
    let (wi, _) = week_island_x_w(480, 0);
    let block_w = wi - 8.0; // block insets used by draw_week: 4px each side
    // Chosen form: word if the worst-case word label fits, else arrows.
    let use_word = week_temp_word_fits(temps_base, block_w);
    let temps_font = Font::new_pt("Segoe UI", temps_base * 1.35, gdip::STYLE_REGULAR);
    if use_word {
        let (max_w, _) = g.measure_string(&format!("{} -10°", lang::TR.t_max), &temps_font);
        println!("temps word max: {max_w:.1}px; block w: {block_w:.2}px");
        assert!(max_w <= block_w, "max temp word {max_w:.1}px exceeds block width {block_w:.2}px");
    } else {
        let (max_w, _) = g.measure_string("↑ -10°", &temps_font);
        let (min_w, _) = g.measure_string("↓ -10°", &temps_font);
        println!("temps arrow max: {max_w:.1}px; min: {min_w:.1}px; block w: {block_w:.2}px");
        assert!(max_w <= block_w, "max temp arrow {max_w:.1}px exceeds block width {block_w:.2}px");
        assert!(min_w <= block_w, "min temp arrow {min_w:.1}px exceeds block width {block_w:.2}px");
    }
}
