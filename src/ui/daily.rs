//! 7-day forecast popup: 500x260 layered toolwindow, mirrors forecast.rs structure.
//! Fetch on open, one daily row per day; any click or Esc closes.

use crate::datetime::Date;
use crate::lang;
use crate::native::{displays, taskbar};
use crate::ui::forecast::precip_color;
use crate::ui::gdip::{self, Bitmap, Font, Graphics, SolidBrush, StringFormat};
use crate::ui::window::{self, WindowHandler};
use crate::weather::{Client, DailyEntry};
use std::sync::Arc;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, IsWindow, PostMessageW, SetForegroundWindow, SetLayeredWindowAttributes,
    ShowWindow, LWA_ALPHA, SW_SHOW, WM_APP, WM_CLOSE, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP,
    WM_PAINT, WM_SIZE, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

pub const DEFAULT_W: i32 = 500;
pub const DEFAULT_H: i32 = 260;

/// Posted to the app window by the worker thread; a Box<Vec<DailyEntry>> rides in lparam.
pub const WM_DAILY_RESULT: u32 = WM_APP + 14;
/// Posted to the app window when the daily window closes (user click / Esc / WM_CLOSE).
pub const WM_DAILY_CLOSED: u32 = WM_APP + 15;

// Fixed dark palette — same family as the graph popup (forecast.rs).
const BG: u32 = 0xFF_18_18_1C;
const GRID: u32 = 0xFF_2D_2D_34;
const LABEL_COLOR: u32 = 0xFF_8C_8C_92;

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

pub struct Daily {
    pub hwnd: HWND,
    app_hwnd: HWND,
    anchor_hwnd: HWND,
    city: String,
    days: Vec<DailyEntry>,
    status: String,
    font_header: Font,
    font_row: Font,
    fmt: StringFormat,
    fmt_far: StringFormat,
    buffer: Option<Bitmap>,
    measure_bmp: Bitmap,
}

impl Daily {
    pub fn new(
        app_hwnd: HWND,
        anchor_hwnd: HWND,
        city: &str,
        bold: bool,
        client: Arc<Client>,
    ) -> Box<Self> {
        let font_style = if bold { gdip::STYLE_BOLD } else { gdip::STYLE_REGULAR };
        let mut boxx = Box::new(Self {
            hwnd: HWND::default(),
            app_hwnd,
            anchor_hwnd,
            city: city.to_string(),
            days: Vec::new(),
            status: lang::texts().loading_forecast.into(),
            font_header: Font::new_pt("Segoe UI", 9.0, gdip::STYLE_BOLD),
            font_row: Font::new_pt("Segoe UI", 8.0, font_style),
            fmt: StringFormat::new(gdip::ALIGN_NEAR, gdip::ALIGN_NEAR),
            fmt_far: StringFormat::new(gdip::ALIGN_FAR, gdip::ALIGN_NEAR),
            buffer: None,
            measure_bmp: Bitmap::new(1, 1),
        });

        let (x, y) = boxx.place_above_anchor(DEFAULT_W, DEFAULT_H);
        let hwnd = window::create(
            w!("WeatherPillDaily"),
            w!(""),
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            WS_POPUP,
            x,
            y,
            DEFAULT_W,
            DEFAULT_H,
            None,
            boxx.as_mut() as *mut Self,
        )
        .expect("daily window");
        boxx.hwnd = hwnd;
        unsafe {
            // Form.Opacity = 0.95, same as the graph popup.
            let _ = SetLayeredWindowAttributes(
                hwnd,
                windows::Win32::Foundation::COLORREF(0),
                242,
                LWA_ALPHA,
            );
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
        boxx.render_frame();

        // Deferred fetch, mirrors forecast.rs:121-134.
        let target = app_hwnd.0 as isize;
        let city = boxx.city.clone();
        std::thread::spawn(move || {
            let days = Box::new(client.get_daily(&city));
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(target as *mut _)),
                    WM_DAILY_RESULT,
                    WPARAM(0),
                    LPARAM(Box::into_raw(days) as isize),
                );
            }
        });
        boxx
    }

    /// The window can die under us only via DestroyWindow from the app's cleanup path.
    pub fn alive(&self) -> bool {
        !self.hwnd.is_invalid() && unsafe { IsWindow(Some(self.hwnd)) }.as_bool()
    }

    pub fn set_days(&mut self, days: Vec<DailyEntry>) {
        self.days = days;
        if self.days.is_empty() {
            self.status = lang::texts().no_forecast.into();
        }
        self.render_frame();
        self.invalidate();
    }

    /// Close paths converge here: post WM_DAILY_CLOSED, then die.
    pub fn close(&mut self) {
        unsafe {
            let _ = PostMessageW(
                Some(self.app_hwnd),
                WM_DAILY_CLOSED,
                WPARAM(0),
                LPARAM(0),
            );
            let _ = DestroyWindow(self.hwnd);
        }
    }

    /// Identical formula to forecast.rs' PlaceAboveOwner, anchored on the graph window.
    fn place_above_anchor(&self, w: i32, h: i32) -> (i32, i32) {
        let screen = displays::from_window(self.anchor_hwnd);
        let wa = screen.map(|m| m.work).unwrap_or(RECT::default());
        // No anchor (HWND invalid / dead): default position at bottom-right of work area.
        let owner_ok = unsafe { IsWindow(Some(self.anchor_hwnd)) }.as_bool();
        if !owner_ok {
            let x = (wa.right - w - 8).max(wa.left);
            let y = (wa.bottom - h - 8).max(wa.top);
            return (x, y);
        }
        let r = taskbar::window_rect(self.anchor_hwnd).unwrap_or_default();
        let x = (r.left).clamp(wa.left, (wa.right - w).max(wa.left));
        let y = r.top - h - 4;
        let y = if y < wa.top { r.bottom + 4 } else { y };
        let y = y.clamp(wa.top, (wa.bottom - h).max(wa.top));
        (x, y)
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

            // Header.
            let header = format!("{} — {}", lang::texts().daily_title, self.city);
            let header_brush = SolidBrush::new(LABEL_COLOR);
            let header_fmt = StringFormat::new(gdip::ALIGN_NEAR, gdip::ALIGN_CENTER);
            g.draw_string(
                &header,
                &self.font_header,
                &header_brush,
                gdip::rectf(14.0, 6.0, 472.0, 20.0),
                &header_fmt,
            );

            // Separator.
            let sep_pen = gdip::Pen::new(GRID, 1.0);
            g.draw_line(&sep_pen, 14.0, 30.0, 486.0, 30.0);

            if self.days.is_empty() {
                let status = self.status.clone();
                let (mw, mh) =
                    Graphics::from_bitmap(&self.measure_bmp).measure_string(&status, &self.font_row);
                let cw = self.client_w() as f32;
                let ch = self.client_h() as f32;
                let brush = SolidBrush::new(LABEL_COLOR);
                g.draw_string(
                    &status,
                    &self.font_row,
                    &brush,
                    gdip::rectf((cw - mw) / 2.0, (ch - mh) / 2.0, mw + 2.0, mh),
                    &self.fmt,
                );
            } else {
                self.draw_rows(&g);
            }
        }
        self.buffer = Some(bmp);
    }

    fn draw_rows(&self, g: &Graphics) {
        for (i, d) in self.days.iter().enumerate() {
            let row_top = 36 + i * 30;
            let ty = row_top as f32 + 8.0;

            let day_brush = SolidBrush::new(LABEL_COLOR);
            g.draw_string(
                &row_label(lang::texts(), i, d.rd),
                &self.font_row,
                &day_brush,
                gdip::rectf(14.0, ty, 110.0, 16.0),
                &self.fmt,
            );

            let desc = lang::weather_description(d.code);
            let text_brush = SolidBrush::new(0xFFFFFFFF);
            g.draw_string(
                desc,
                &self.font_row,
                &text_brush,
                gdip::rectf(128.0, ty, 220.0, 16.0),
                &self.fmt,
            );

            let temps = format!("{:.0}° / {:.0}°", d.t_min, d.t_max);
            g.draw_string(
                &temps,
                &self.font_row,
                &text_brush,
                gdip::rectf(280.0, ty, 116.0, 16.0),
                &self.fmt_far,
            );

            let precip_brush = SolidBrush::new(precip_color(d.precip_pct));
            g.draw_string(
                &format!("{}%", d.precip_pct),
                &self.font_row,
                &precip_brush,
                gdip::rectf(400.0, ty, 86.0, 16.0),
                &self.fmt_far,
            );

            let hairline = gdip::Pen::new(GRID, 1.0);
            g.draw_line(&hairline, 14.0, row_top as f32 + 29.0, 486.0, row_top as f32 + 29.0);
        }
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
}

impl WindowHandler for Daily {
    fn message(&mut self, _hwnd: HWND, msg: u32, wparam: WPARAM, _lparam: LPARAM) -> Option<LRESULT> {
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
            WM_KEYDOWN => {
                if wparam.0 as u32 == VK_ESCAPE.0 as u32 {
                    self.close();
                }
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                self.close();
                Some(LRESULT(0))
            }
            WM_CLOSE => {
                self.close();
                Some(LRESULT(0))
            }
            _ => None,
        }
    }
}

impl Drop for Daily {
    fn drop(&mut self) {
        if unsafe { IsWindow(Some(self.hwnd)) }.as_bool() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
