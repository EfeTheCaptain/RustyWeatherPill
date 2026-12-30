//! Themed settings dialog, port of WeatherPill/SettingsForm.cs (General/Position/Appearance
//! tabs flattened into one page) on the TaskbarPray dialog foundation: Save persists through
//! the host, Cancel reverts to the opening snapshot.

use crate::config::{GRAPH_TEXT_SCALES, Settings};
use crate::lang;
use crate::native::displays;
use crate::ui::controls::{self, ButtonKind};
use crate::ui::theme;
use crate::ui::window::{self, WindowHandler};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{CreatePen, DeleteObject, DrawTextW, HFONT, HDC, Polyline, SelectObject, SetBkMode, SetTextColor, PS_SOLID, TRANSPARENT, DT_LEFT, DT_NOCLIP, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, DestroyWindow, DispatchMessageW, GetMessageW, GetWindowRect,
    IsDialogMessageW, MessageBoxW, MoveWindow, PostMessageW, PostQuitMessage,
    SetForegroundWindow, ShowWindow, TranslateMessage,
    MB_ICONWARNING, MB_OK, MESSAGEBOX_STYLE, MSG, SW_SHOW, WM_CLOSE,
    WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC,
    WM_APP, WM_DRAWITEM, WM_ERASEBKGND, WM_KEYDOWN, WS_CAPTION, WS_EX_DLGMODALFRAME,
    WS_EX_TOPMOST, WS_SYSMENU,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsResult {
    Ok,
    Cancel,
}

/// What the dialog needs from the app; App implements it.
pub trait SettingsHost {
    fn cfg(&mut self) -> &mut Settings;
    /// Re-apply theme/widget config from the (mutated-in-place) cfg, without raising windows.
    fn apply(&mut self);
    fn apply_live(&mut self, old_cfg: &Settings);
}

// Layout: compact, balanced settings page with consistent alignment and proportions.
// Dimensions are logical 96-DPI units; Dialog::s() applies the monitor DPI scale and the
// Interface size scale on top.
const M: i32 = 20;
const CTRL_H: i32 = 32;
const ROW_H: i32 = 45;
const SECTION_H: i32 = 20;
const LABEL_W: i32 = 176;
const CTRL_W: i32 = 220;
const SMALL_W: i32 = 120;
const TINY_W: i32 = 64;
const OFFSET_W: i32 = 80;
const BTN_W: i32 = 128;
const BTN_H: i32 = 34;
const CLIENT_W: i32 = 585;
// Content height at scale 1.0: M + 3 sections + tip row + action row + M (mirrors build()).
const CLIENT_H: i32 = 789;
const CARD_LEFT: i32 = 16;
const CARD_W: i32 = CLIENT_W - 32;
const INNER_LEFT: i32 = CARD_LEFT + 20;
const CTRL_RIGHT: i32 = CARD_LEFT + CARD_W - 40; // 529

/// Deferred UI rebuild after Save changes Interface size (posted, never inside a button click).
const WM_APP_REBUILD: u32 = WM_APP + 21;
const ID_SAVE: i32 = 1001;
const ID_CANCEL: i32 = 1002;
const ID_CITY: i32 = 1003;
const ID_OFFSET_X: i32 = 1004;
const ID_OFFSET_Y: i32 = 1005;
const ID_FONT: i32 = 1006;
const ID_FONT_SIZE: i32 = 1007;
const ID_GRAPH: i32 = 1009;
const ID_UI_SMALL: i32 = 1011;
const ID_UI_MEDIUM: i32 = 1012;
const ID_UI_LARGE: i32 = 1013;
const ID_LANGUAGE: i32 = 1014;
const ID_SHOW_PILL: i32 = 1015;
const ID_GRAPH_BOLD: i32 = 1016;
const ID_GRAPH_TEXT: i32 = 1017;

const GRAPH_SCALES: [f32; 7] = [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
const UI_SIZES: [&str; 3] = ["Small", "Medium", "Large"];

struct Dialog {
    host: *mut dyn SettingsHost,
    hwnd: HWND,
    result: Option<SettingsResult>,
    /// Physical layout scale: monitor DPI scale * interface-size scale (fit to work area).
    scale: f32,
    dpi: u32,
    ui_scale: f32,
    font_pt: f32,
    brushes: controls::Brushes,
    font: HFONT,
    header_font: HFONT,
    tip_font: HFONT,
    tip_rect: RECT,
    tick_rect: RECT,
    saved_tick: bool,
    section_cards: [RECT; 3],
    section_headers: [RECT; 3],
    fonts: Vec<String>,
    ui_size_sel: usize,
    show_pill_sel: bool,
    bold_sel: bool,
    label_hwnds: Vec<HWND>,
    children: Vec<HWND>,
}

/// Desired (font point size, layout scale) for each Interface size preset.
fn ui_metrics(ui_size: &str) -> (f32, f32) {
    match ui_size {
        "Small" => (12.0, 0.88),
        "Large" => (16.0, 1.14),
        _ => (14.0, 1.0),
    }
}

/// Modal settings dialog on the current thread (nested message loop).
pub fn run(host: &mut dyn SettingsHost) -> SettingsResult {
    // Erase the borrow lifetime; the nested modal loop below keeps `host` alive and on-thread.
    let host_ptr: *mut dyn SettingsHost = unsafe { std::mem::transmute(host) };

    let mut dlg = Box::new(Dialog {
        host: host_ptr,
        hwnd: HWND::default(),
        result: None,
        scale: 1.0,
        dpi: 96,
        ui_scale: 1.0,
        font_pt: 14.0,
        brushes: controls::Brushes::new(),
        font: HFONT::default(),
        header_font: HFONT::default(),
        tip_font: HFONT::default(),
        tip_rect: RECT::default(),
        tick_rect: RECT::default(),
        saved_tick: false,
        section_cards: [RECT::default(); 3],
        section_headers: [RECT::default(); 3],
        fonts: controls::font_families(),
        ui_size_sel: 1,
        show_pill_sel: false,
        bold_sel: false,
        label_hwnds: Vec::new(),
        children: Vec::new(),
    });

    let hwnd = window::create(
        w!("WeatherPillSettings"),
        w!("WeatherPill Settings"),
        WS_EX_DLGMODALFRAME | WS_EX_TOPMOST,
        WS_CAPTION | WS_SYSMENU,
        i32::MIN,
        i32::MIN,
        200,
        200,
        None,
        dlg.as_mut() as *mut Dialog,
    )
    .expect("settings window");
    dlg.hwnd = hwnd;

    if theme::current().is_dark {
        let dark: i32 = 1;
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const _ as *const core::ffi::c_void,
                4,
            );
        }
    }

    {
        let pref: i32 = 2; // DWMWCP_ROUND
        unsafe {
            let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                hwnd,
                windows::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const i32 as *const _,
                std::mem::size_of::<i32>() as u32,
            );
        }
    }

    dlg.dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
    dlg.recompute_metrics();
    dlg.create_fonts();
    dlg.build();
    dlg.place_window();
    dlg.load_values();
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }

    let mut msg = MSG::default();
    unsafe {
        while dlg.result.is_none() {
            if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
                PostQuitMessage(msg.wParam.0 as i32); // re-post so the outer loop exits too
                break;
            }
            if IsDialogMessageW(dlg.hwnd, &msg).as_bool() {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    dlg.result.take().unwrap_or(SettingsResult::Cancel)
}

impl Drop for Dialog {
    fn drop(&mut self) {
        self.delete_fonts();
    }
}

impl Dialog {
    fn host(&mut self) -> &mut dyn SettingsHost {
        unsafe { &mut *self.host }
    }

    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }

    fn work_rect(&self) -> RECT {
        displays::primary().map(|m| m.work).unwrap_or(RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        })
    }

    /// Outer window size for a given physical client size.
    fn window_frame(cw: i32, ch: i32) -> (i32, i32) {
        let mut rc = RECT { left: 0, top: 0, right: cw.max(1), bottom: ch.max(1) };
        unsafe {
            let _ = AdjustWindowRectEx(&mut rc, WS_CAPTION | WS_SYSMENU, false, WS_EX_DLGMODALFRAME);
        }
        (rc.right - rc.left, rc.bottom - rc.top)
    }

    /// Pick layout scale from Interface size, clamped so the whole dialog (including the
    /// action row) fits inside the monitor work area. Font size shrinks with the clamp so
    /// text and layout stay in proportion on small screens / high DPI.
    fn recompute_metrics(&mut self) {
        let ui = self.host().cfg().ui_size.clone();
        let (desired_pt, desired_scale) = ui_metrics(&ui);
        let dpi_scale = self.dpi as f32 / 96.0;
        let work = self.work_rect();
        let max_w = ((work.right - work.left) - 16).max(240) as f32;
        let max_h = ((work.bottom - work.top) - 16).max(240) as f32;
        let cw = (CLIENT_W as f32 * dpi_scale * desired_scale).round().max(1.0) as i32;
        let ch = (CLIENT_H as f32 * dpi_scale * desired_scale).round().max(1.0) as i32;
        let (ww, wh) = Self::window_frame(cw, ch);
        let frame_w = (ww - cw) as f32;
        let frame_h = (wh - ch) as f32;
        let fit_w = (max_w - frame_w) / (CLIENT_W as f32 * dpi_scale);
        let fit_h = (max_h - frame_h) / (CLIENT_H as f32 * dpi_scale);
        let ui_scale = desired_scale.min(fit_w).min(fit_h).max(0.5);
        let ratio = if desired_scale > 0.0 {
            (ui_scale / desired_scale).clamp(0.7, 1.0)
        } else {
            1.0
        };
        self.ui_scale = ui_scale;
        self.scale = dpi_scale * ui_scale;
        self.font_pt = desired_pt * ratio;
    }

    fn delete_fonts(&mut self) {
        unsafe {
            for f in [self.font, self.tip_font, self.header_font] {
                if !f.is_invalid() {
                    let _ = DeleteObject(f.into());
                }
            }
        }
        self.font = HFONT::default();
        self.tip_font = HFONT::default();
        self.header_font = HFONT::default();
    }

    fn create_fonts(&mut self) {
        self.delete_fonts();
        let dpi = self.dpi.max(96);
        let k = self.font_pt / 14.0;
        self.font = controls::ui_font(&theme::family(), self.font_pt, false, false, dpi);
        self.tip_font = controls::ui_font(&theme::family(), 10.0 * k, false, true, dpi);
        self.header_font = controls::ui_font(&theme::family(), 11.0 * k, false, false, dpi);
    }

    fn place_window(&self) {
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: self.s(CLIENT_W),
            bottom: self.s(CLIENT_H),
        };
        unsafe {
            let _ = AdjustWindowRectEx(&mut rc, WS_CAPTION | WS_SYSMENU, false, WS_EX_DLGMODALFRAME);
        }
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        let work = self.work_rect();
        let max_x = (work.right - w).max(work.left);
        let max_y = (work.bottom - h).max(work.top);
        let x = (work.left + ((work.right - work.left) - w) / 2).clamp(work.left, max_x);
        let y = (work.top + ((work.bottom - work.top) - h) / 2).clamp(work.top, max_y);
        unsafe {
            let _ = MoveWindow(self.hwnd, x, y, w, h, false);
        }
    }

    // --- construction ---

    fn lbl(&mut self, text: &str, x: i32, y: i32, w: i32, dim: bool) -> HWND {
        let h = controls::label(self.hwnd, text, self.s(x), self.s(y) + 2, self.s(w), self.s(30));
        controls::set_font(h, self.font);
        self.label_hwnds.push(h);
        self.children.push(h);
        let _ = dim;
        h
    }

    fn edit_at(&mut self, id: i32, text: &str, x: i32, y: i32, w: i32) -> HWND {
        let h = controls::edit(self.hwnd, text, self.s(x), self.s(y), self.s(w), self.s(CTRL_H), id);
        controls::set_font(h, self.font);
        self.children.push(h);
        h
    }

    fn combo_at(&mut self, id: i32, x: i32, y: i32, w: i32) -> HWND {
        let h = controls::combo(self.hwnd, self.s(x), self.s(y), self.s(w), self.s(400), id);
        controls::set_font(h, self.font);
        controls::combo_set_item_height(h, self.s(CTRL_H));
        self.children.push(h);
        h
    }

    fn btn_at(&mut self, id: i32, text: &str, x: i32, y: i32, w: i32, h: i32) -> HWND {
        let b = controls::button(self.hwnd, text, self.s(x), self.s(y), self.s(w), self.s(h), id);
        controls::set_font(b, self.font);
        self.children.push(b);
        b
    }

    /// Width (in layout logical units) of a self-labelled toggle button: measured text width
    /// plus padding, allowed to use the full card row so long Turkish labels never clip.
    fn self_labelled_width(&self, text: &str) -> i32 {
        let measured = controls::measure_text_at_dpi(self.font, text, self.dpi);
        let logical = (measured as f32 / self.ui_scale.max(0.1)).ceil() as i32;
        (logical + 28).clamp(72, CTRL_RIGHT - INNER_LEFT - 8)
    }

    fn build(&mut self) {
        // All coordinates here are logical layout units; s() scales them once at creation
        // or paint time.
        let mut y = M;
        let card_left = CARD_LEFT;
        let card_w = CARD_W;
        let card_right = card_left + card_w;
        let inner_left = INNER_LEFT;
        let inner_top_pad = 12; // inner top padding below card border
        let header_gap = 12;    // gap between section header and card top
        let bottom_pad = 14;    // padding below last row to card bottom
        let section_gap = 14;   // gap between card bottom and next section header

        // --- Location ---
        self.section_headers[0] = RECT { left: card_left, top: y, right: card_left + card_w, bottom: y + SECTION_H };
        y += SECTION_H;
        let card_top = y + header_gap;
        y = card_top + inner_top_pad;
        self.lbl(lang::texts().lbl_city, inner_left, y, LABEL_W, false);
        let city_x = CTRL_RIGHT - CTRL_W;
        self.edit_at(ID_CITY, "", city_x, y, CTRL_W);
        let card_bottom = y + CTRL_H + bottom_pad;
        y = card_bottom + section_gap;
        self.section_cards[0] = RECT { left: card_left, top: card_top, right: card_right, bottom: card_bottom };

        // --- Widget Position ---
        self.section_headers[1] = RECT { left: card_left, top: y, right: card_left + card_w, bottom: y + SECTION_H };
        y += SECTION_H;
        let card_top = y + header_gap;
        y = card_top + inner_top_pad;
        // Horizontal offset row
        self.lbl(lang::texts().lbl_offset_x, inner_left, y, LABEL_W, false);
        let off_x_x = CTRL_RIGHT - OFFSET_W;
        self.edit_at(ID_OFFSET_X, "", off_x_x, y, OFFSET_W);
        y += ROW_H;
        // Vertical offset row
        self.lbl(lang::texts().lbl_offset_y, inner_left, y, LABEL_W, false);
        let off_y_x = CTRL_RIGHT - OFFSET_W;
        self.edit_at(ID_OFFSET_Y, "", off_y_x, y, OFFSET_W);
        let card_bottom = y + CTRL_H + bottom_pad;
        y = card_bottom + section_gap;
        self.section_cards[1] = RECT { left: card_left, top: card_top, right: card_right, bottom: card_bottom };

        // --- Appearance ---
        self.section_headers[2] = RECT { left: card_left, top: y, right: card_left + card_w, bottom: y + SECTION_H };
        y += SECTION_H;
        let card_top = y + header_gap;
        y = card_top + inner_top_pad;
        self.lbl(lang::texts().lbl_font_family, inner_left, y, LABEL_W, false);
        let font_x = CTRL_RIGHT - CTRL_W;
        let fonts = self.combo_at(ID_FONT, font_x, y, CTRL_W);
        for f in self.fonts.clone() {
            controls::combo_add(fonts, &f);
        }
        controls::combo_set_dropped_width(fonts, 600);
        y += ROW_H;

        self.lbl(lang::texts().lbl_font_size, inner_left, y, LABEL_W, false);
        let font_size_x = CTRL_RIGHT - TINY_W;
        self.edit_at(ID_FONT_SIZE, "", font_size_x, y, TINY_W);
        y += ROW_H;

        self.lbl(lang::texts().lbl_graph_scale, inner_left, y, LABEL_W, false);
        let graph_x = CTRL_RIGHT - SMALL_W;
        let graph = self.combo_at(ID_GRAPH, graph_x, y, SMALL_W);
        for g in GRAPH_SCALES {
            controls::combo_add(graph, &format!("{:.2}x", g));
        }
        controls::combo_set_dropped_width(graph, 220);
        y += ROW_H;

        // Graph text size row: label left, combo right edge at CTRL_RIGHT.
        self.lbl(lang::texts().lbl_graph_text_size, inner_left, y, LABEL_W, false);
        let text_x = CTRL_RIGHT - SMALL_W;
        let text_combo = self.combo_at(ID_GRAPH_TEXT, text_x, y, SMALL_W);
        for (i, _scale) in GRAPH_TEXT_SCALES.iter().enumerate() {
            let label = match i {
                0 => lang::texts().small,
                1 => lang::texts().medium,
                _ => lang::texts().large,
            };
            controls::combo_add(text_combo, label);
        }
        controls::combo_set_dropped_width(text_combo, 220);
        y += ROW_H;

        self.lbl(lang::texts().lbl_ui_size, inner_left, y, LABEL_W, false);
        let bw = 88;
        let gap = 10;
        let ui_x = CTRL_RIGHT - (3 * bw + 2 * gap);
        self.btn_at(ID_UI_SMALL, lang::texts().small, ui_x, y, bw, CTRL_H);
        self.btn_at(ID_UI_MEDIUM, lang::texts().medium, ui_x + bw + gap, y, bw, CTRL_H);
        self.btn_at(ID_UI_LARGE, lang::texts().large, ui_x + 2 * (bw + gap), y, bw, CTRL_H);
        y += ROW_H;
        self.lbl(lang::texts().lbl_language, inner_left, y, LABEL_W, false);
        let lang = self.combo_at(ID_LANGUAGE, CTRL_RIGHT - SMALL_W, y, SMALL_W);
        controls::combo_add(lang, lang::texts().combo_auto);
        controls::combo_add(lang, lang::texts().combo_english);
        controls::combo_add(lang, lang::texts().combo_turkish);
        controls::combo_set_dropped_width(lang, 220);
        y += ROW_H;
        // pill toggle: a single self-labelled toggle button (checkbox-style row)
        let pill_w = self.self_labelled_width(lang::texts().lbl_show_pill);
        let pill_x = CTRL_RIGHT - pill_w;
        self.btn_at(ID_SHOW_PILL, lang::texts().lbl_show_pill, pill_x, y, pill_w, CTRL_H);
        // Advance past the pill row so the bold toggle sits below it (no overlap).
        y += ROW_H;
        // graph text bold: same self-labelled toggle pattern, placed after the pill row.
        let bold_w = self.self_labelled_width(lang::texts().lbl_graph_bold);
        let bold_x = CTRL_RIGHT - bold_w;
        self.btn_at(ID_GRAPH_BOLD, lang::texts().lbl_graph_bold, bold_x, y, bold_w, CTRL_H);
        let card_bottom = y + CTRL_H + bottom_pad;
        y = card_bottom + section_gap;
        self.section_cards[2] = RECT { left: card_left, top: card_top, right: card_right, bottom: card_bottom };

        // Keep the usage hint visually separate from editable settings.
        // Drawn via DrawTextW in WM_ERASEBKGND with word-wrap; stored rect used at paint time.
        self.tip_rect = RECT {
            left: M,
            top: y + 2,
            right: CLIENT_W - M,
            bottom: y + 2 + 32,
        };
        y += ROW_H;

        // Actions share a baseline and sit flush to the lower-right edge.
        let cancel_x = CLIENT_W - M - 2 * BTN_W - 12;
        self.btn_at(ID_CANCEL, lang::texts().cancel, cancel_x, y - 2, BTN_W, BTN_H);
        self.btn_at(ID_SAVE, lang::texts().save, CLIENT_W - M - BTN_W, y - 2, BTN_W, BTN_H);
        self.tick_rect = RECT {
            left: M,
            top: y - 2,
            right: cancel_x - 12,
            bottom: y - 2 + BTN_H,
        };
    }

    /// Rebuild all child controls after the Interface size changes so the dialog text,
    /// spacing and window size all match the newly saved value immediately.
    fn rebuild_for_ui_size(&mut self) {
        self.destroy_children();
        self.recompute_metrics();
        self.create_fonts();
        self.build();
        self.place_window();
        self.load_values();
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(self.hwnd), None, true);
        }
    }

    fn destroy_children(&mut self) {
        for h in self.children.drain(..) {
            if !h.is_invalid() {
                unsafe {
                    let _ = DestroyWindow(h);
                }
            }
        }
        self.label_hwnds.clear();
    }

    fn tick_rect_phys(&self) -> RECT {
        RECT {
            left: self.s(self.tick_rect.left),
            top: self.s(self.tick_rect.top),
            right: self.s(self.tick_rect.right),
            bottom: self.s(self.tick_rect.bottom),
        }
    }

    fn invalidate_tick(&self) {
        let r = self.tick_rect_phys();
        if r.right > r.left && r.bottom > r.top {
            unsafe {
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(self.hwnd), Some(&r as *const RECT), true);
            }
        }
    }

    fn clear_saved_tick(&mut self) {
        if self.saved_tick {
            self.saved_tick = false;
            self.invalidate_tick();
        }
    }

    fn show_saved_tick(&mut self) {
        self.saved_tick = true;
        self.invalidate_tick();
    }

    fn refresh_toggle_paints(&self) {
        for id in [ID_SHOW_PILL, ID_GRAPH_BOLD, ID_UI_SMALL, ID_UI_MEDIUM, ID_UI_LARGE] {
            let h = self.item(id);
            if !h.is_invalid() {
                unsafe {
                    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(h), None, true);
                }
            }
        }
    }

    /// Green check mark + "Saved" label in the footer, drawn on WM_ERASEBKGND.
    fn draw_saved_tick(&self, hdc: HDC) {
        if !self.saved_tick {
            return;
        }
        let rc = self.tick_rect_phys();
        if rc.right <= rc.left || rc.bottom <= rc.top {
            return;
        }
        let color = controls::colorref(theme::current().good);
        let h = rc.bottom - rc.top;
        let cw = (h as f32 * 0.40).round().max(8.0) as i32;
        let gap = self.s(8).max(4);
        let cy = rc.top + h / 2;
        let x0 = rc.left + self.s(2);
        let pts = [
            POINT { x: x0, y: cy + h / 14 },
            POINT { x: x0 + cw * 34 / 100, y: cy + h * 22 / 100 },
            POINT { x: x0 + cw, y: cy - h * 20 / 100 },
        ];
        let pen_w = ((2.2 * self.scale).round() as i32).max(2);
        unsafe {
            let pen = CreatePen(PS_SOLID, pen_w, color);
            let old_pen = SelectObject(hdc, pen.into());
            let _ = Polyline(hdc, &pts);
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(pen.into());

            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, color);
            let old_font = SelectObject(hdc, self.font.into());
            let text = lang::texts().saved;
            let mut wide: Vec<u16> = text.encode_utf16().collect();
            let mut tr = RECT {
                left: x0 + cw + gap,
                top: rc.top,
                right: rc.right,
                bottom: rc.bottom,
            };
            DrawTextW(hdc, &mut wide, &mut tr, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOCLIP);
            SelectObject(hdc, old_font);
        }
    }

    fn load_values(&mut self) {
        let cfg = self.host().cfg().clone();
        let item = |id: i32| -> HWND {
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(self.hwnd), id)
                    .unwrap_or_default()
            }
        };
        controls::set_text(item(ID_CITY), &cfg.city);
        controls::set_text(item(ID_OFFSET_X), &cfg.widget_offset.to_string());
        controls::set_text(item(ID_OFFSET_Y), &cfg.offset_y.to_string());
        controls::set_text(item(ID_FONT_SIZE), &format!("{:.1}", cfg.font_size));
        let font_sel = index_of(&self.fonts, &cfg.font_family)
            .or_else(|| index_of(&self.fonts, "Segoe UI"))
            .unwrap_or(0);
        controls::combo_set(item(ID_FONT), font_sel as i32);
        let graph_i = nearest_scale(cfg.graph_w as f32);
        controls::combo_set(item(ID_GRAPH), graph_i as i32);
        let text_i = nearest_text_scale(cfg.graph_text_scale);
        controls::combo_set(item(ID_GRAPH_TEXT), text_i as i32);
        let ui_i = UI_SIZES
            .iter()
            .position(|s| s.eq_ignore_ascii_case(&cfg.ui_size))
            .unwrap_or(1);
        self.ui_size_sel = ui_i;
        let lang_i = ["Auto", "English", "Turkish"]
            .iter()
            .position(|s| s.eq_ignore_ascii_case(&cfg.language))
            .unwrap_or(0);
        controls::combo_set(item(ID_LANGUAGE), lang_i as i32);
        self.show_pill_sel = cfg.show_pill;
        self.bold_sel = cfg.graph_text_bold;
    }

    // --- commit ---

    fn save(&mut self) {
        let city = controls::get_text(self.item(ID_CITY)).trim().to_string();
        if city.is_empty() {
            self.msg(lang::texts().city_required, "WeatherPill", MB_ICONWARNING);
            return;
        }

        let old_cfg = self.host().cfg().clone();
        let was_lang = lang::active();

        // Read every control first, then commit to the host config once.
        let widget_offset = controls::get_text(self.item(ID_OFFSET_X))
            .trim()
            .parse()
            .unwrap_or(self.host().cfg().widget_offset);
        let offset_y = controls::get_text(self.item(ID_OFFSET_Y))
            .trim()
            .parse()
            .unwrap_or(self.host().cfg().offset_y);
        let mut font_family = self.host().cfg().font_family.clone();
        let font_sel = controls::combo_sel(self.item(ID_FONT));
        if font_sel >= 0 {
            let family = controls::combo_item_text(self.item(ID_FONT), font_sel as u32);
            if !family.is_empty() {
                font_family = family;
            }
        }
        let font_size = controls::get_text(self.item(ID_FONT_SIZE))
            .trim()
            .parse::<f64>()
            .unwrap_or(self.host().cfg().font_size)
            .clamp(6.0, 36.0);
        let mut graph_w = 0;
        let mut graph_h = 0;
        let graph_i = controls::combo_sel(self.item(ID_GRAPH));
        if (0..GRAPH_SCALES.len() as i32).contains(&graph_i) {
            let scale = GRAPH_SCALES[graph_i as usize];
            graph_w = (480.0 * scale).round() as i32;
            graph_h = (240.0 * scale).round() as i32;
        }
        let mut graph_text_scale = self.host().cfg().graph_text_scale;
        let text_i = controls::combo_sel(self.item(ID_GRAPH_TEXT));
        if (0..GRAPH_TEXT_SCALES.len() as i32).contains(&text_i) {
            graph_text_scale = GRAPH_TEXT_SCALES[text_i as usize];
        }
        let ui_size = UI_SIZES[self.ui_size_sel].to_string();

        let lang_sel = controls::combo_sel(self.item(ID_LANGUAGE));
        let language = ["Auto", "English", "Turkish"]
            .get(lang_sel.max(0) as usize)
            .copied()
            .unwrap_or("Auto")
            .to_string();

        let show_pill = self.show_pill_sel;
        let bold = self.bold_sel;

        // Also refresh the font family's textual fallback when the combo lists it oddly.
        let cfg = self.host().cfg();
        cfg.city = city;
        cfg.widget_offset = widget_offset;
        cfg.offset_y = offset_y;
        cfg.font_family = font_family;
        cfg.font_size = font_size;
        cfg.ui_size = ui_size.clone();
        cfg.language = language;
        cfg.graph_w = graph_w;
        cfg.graph_h = graph_h;
        cfg.show_pill = show_pill;
        cfg.graph_text_bold = bold;
        cfg.graph_text_scale = graph_text_scale;
        cfg.sanitize();
        let lang_changed = lang::resolve(&cfg.language) != was_lang;
        let ui_changed = old_cfg.ui_size != ui_size;
        self.host().apply_live(&old_cfg);
        self.host().cfg().clone().save();
        if ui_changed {
            // Rebuild at the newly saved interface size so text, spacing and
            // window size all update immediately (no reopen needed). Posted so
            // the Save button is not destroyed while handling its own click.
            unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_APP_REBUILD, WPARAM(0), LPARAM(0));
            }
        } else if lang_changed {
            self.relabel_controls();
            self.refresh_toggle_paints();
        } else {
            self.refresh_toggle_paints();
        }
        self.show_saved_tick();
    }

    fn relabel_controls(&mut self) {
        let t = lang::texts();
        let label_texts = [
            t.lbl_city,
            t.lbl_offset_x,
            t.lbl_offset_y,
            t.lbl_font_family,
            t.lbl_font_size,
            t.lbl_graph_scale,
            t.lbl_graph_text_size,
            t.lbl_ui_size,
            t.lbl_language,
        ];
        for (h, s) in self.label_hwnds.iter().zip(label_texts.iter()) {
            controls::set_text(*h, s);
        }
        for (id, s) in [
            (ID_SAVE, t.save),
            (ID_CANCEL, t.cancel),
            (ID_UI_SMALL, t.small),
            (ID_UI_MEDIUM, t.medium),
            (ID_UI_LARGE, t.large),
            (ID_SHOW_PILL, t.lbl_show_pill),
            (ID_GRAPH_BOLD, t.lbl_graph_bold),
        ] {
            let h = self.item(id);
            controls::set_text(h, s);
            unsafe {
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(h), None, false);
            }
        }
        let lang_h = self.item(ID_LANGUAGE);
        let sel = controls::combo_sel(lang_h);
        controls::combo_clear(lang_h);
        controls::combo_add(lang_h, t.combo_auto);
        controls::combo_add(lang_h, t.combo_english);
        controls::combo_add(lang_h, t.combo_turkish);
        controls::combo_set(lang_h, sel);
        let text_h = self.item(ID_GRAPH_TEXT);
        let text_sel = controls::combo_sel(text_h);
        controls::combo_clear(text_h);
        controls::combo_add(text_h, t.small);
        controls::combo_add(text_h, t.medium);
        controls::combo_add(text_h, t.large);
        controls::combo_set(text_h, text_sel);
        self.resize_show_pill();
        self.resize_self_labelled(ID_GRAPH_BOLD, lang::texts().lbl_graph_bold);
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(self.hwnd), None, true);
        }
    }

    fn resize_self_labelled(&mut self, id: i32, text: &str) {
        let h = self.item(id);
        if h.is_invalid() {
            return;
        }
        let w = self.self_labelled_width(text);
        unsafe {
            let mut r = RECT::default();
            if GetWindowRect(h, &mut r).is_err() {
                return;
            }
            let mut pt = POINT { x: r.left, y: r.top };
            let _ = ScreenToClient(self.hwnd, &mut pt);
            // Pin the right edge at CTRL_RIGHT: x = CTRL_RIGHT - w (preserve the current y).
            let x = CTRL_RIGHT - w;
            let _ = MoveWindow(h, self.s(x), pt.y, self.s(w), self.s(CTRL_H), true);
        }
    }

    fn resize_show_pill(&mut self) {
        self.resize_self_labelled(ID_SHOW_PILL, lang::texts().lbl_show_pill);
    }

    fn item(&self, id: i32) -> HWND {
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(self.hwnd), id).unwrap_or_default()
        }
    }

    fn msg(&self, body: &str, title: &str, icon: MESSAGEBOX_STYLE) {
        unsafe {
            let b = window::utf16z(body);
            let t = window::utf16z(title);
            let _ = MessageBoxW(
                Some(self.hwnd),
                windows::core::PCWSTR(b.as_ptr()),
                windows::core::PCWSTR(t.as_ptr()),
                icon | MB_OK,
            );
        }
    }

    fn finish(&mut self, result: SettingsResult) {
        if self.result.is_none() {
            self.result = Some(result);
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

fn index_of(list: &[String], needle: &str) -> Option<usize> {
    list.iter().position(|n| n.eq_ignore_ascii_case(needle))
}

fn nearest_scale(graph_w: f32) -> usize {
    let scale = graph_w / 480.0;
    let mut best = 0;
    for (i, s) in GRAPH_SCALES.iter().enumerate() {
        if (s - scale).abs() < (GRAPH_SCALES[best] - scale).abs() {
            best = i;
        }
    }
    best
}

fn nearest_text_scale(scale: f32) -> usize {
    let mut best = 0;
    for (i, s) in GRAPH_TEXT_SCALES.iter().enumerate() {
        if (s - scale).abs() < (GRAPH_TEXT_SCALES[best] - scale).abs() {
            best = i;
        }
    }
    best
}

impl WindowHandler for Dialog {
    fn message(&mut self, _hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_ERASEBKGND => {
                let mut rc = RECT::default();
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(self.hwnd, &mut rc);
                    let hdc = HDC(wparam.0 as *mut _);
                    let brush = windows::Win32::Graphics::Gdi::CreateSolidBrush(
                        ctl_color_of(theme::current().panel),
                    );
                    windows::Win32::Graphics::Gdi::FillRect(hdc, &rc, brush);
                    let _ = windows::Win32::Graphics::Gdi::DeleteObject(brush.into());

                    // Section cards: rounded-rect panels behind each section.
                    // Outer pass draws the border color, inner pass (1px inset) draws the panel fill.
                    let p = theme::current();
                    let card_radius = self.s(8);
                    for card in self.section_cards.iter() {
                        if card.left == 0 && card.top == 0 && card.right == 0 && card.bottom == 0 {
                            continue; // not yet initialized
                        }
                        let cx = self.s(card.left);
                        let cy = self.s(card.top);
                        let cw = self.s(card.right - card.left);
                        let ch = self.s(card.bottom - card.top);

                        // Outer: border color fill (full rect)
                        controls::fill_round_rect(
                            hdc,
                            cx, cy, cw, ch,
                            card_radius,
                            theme::BORDER,
                        );
                        // Inner: panel color fill (1px inset)
                        let inner = RECT { left: cx + 1, top: cy + 1, right: cx + cw - 1, bottom: cy + ch - 1 };
                        if inner.right > inner.left && inner.bottom > inner.top {
                            controls::fill_round_rect(
                                hdc,
                                inner.left, inner.top,
                                inner.right - inner.left, inner.bottom - inner.top,
                                card_radius,
                                p.panel,
                            );
                        }
                    }

                    // Section headers: 11pt, uppercase, text_dim, drawn above each card.
                    let section_names = [lang::texts().sec_location, lang::texts().sec_position, lang::texts().sec_appearance];
                    let old_header_font = SelectObject(hdc, self.header_font.into());
                    SetBkMode(hdc, TRANSPARENT);
                    SetTextColor(hdc, controls::colorref(theme::current().text_dim));
                    for (i, name) in section_names.iter().enumerate() {
                        let hdr = self.section_headers[i];
                        if hdr.left == 0 && hdr.top == 0 && hdr.right == 0 && hdr.bottom == 0 {
                            continue;
                        }
                        let mut hdr_rc = RECT {
                            left: self.s(hdr.left),
                            top: self.s(hdr.top),
                            right: self.s(hdr.right),
                            bottom: self.s(hdr.bottom),
                        };
                        let mut wide: Vec<u16> = name.encode_utf16().collect();
                        DrawTextW(hdc, &mut wide, &mut hdr_rc, DT_LEFT | DT_SINGLELINE | DT_NOCLIP);
                    }
                    SelectObject(hdc, old_header_font);

                    // Tip text: italic, wrapped, text_dim color.
                    let tip_text = lang::texts().tip;
                    let old_font = SelectObject(hdc, self.tip_font.into());
                    SetBkMode(hdc, TRANSPARENT);
                    SetTextColor(hdc, controls::colorref(theme::current().text_dim));
                    let mut wide: Vec<u16> = tip_text.encode_utf16().collect();
                    let mut tip_rc = self.tip_rect;
                    tip_rc.left = self.s(tip_rc.left);
                    tip_rc.top = self.s(tip_rc.top);
                    tip_rc.right = self.s(tip_rc.right);
                    tip_rc.bottom = self.s(tip_rc.bottom);
                    DrawTextW(hdc, &mut wide, &mut tip_rc, DT_LEFT | DT_WORDBREAK | DT_NOCLIP);
                    SelectObject(hdc, old_font);

                    self.draw_saved_tick(hdc);
                }
                Some(LRESULT(1))
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                let p = theme::current();
                let hdc = HDC(wparam.0 as *mut _);
                let brush = controls::ctl_colors(hdc, p.text, p.panel, self.brushes.panel);
                Some(LRESULT(brush.0 as isize))
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                let p = theme::current();
                let hdc = HDC(wparam.0 as *mut _);
                let brush = controls::ctl_colors(hdc, p.text, p.bg_hover, self.brushes.field);
                Some(LRESULT(brush.0 as isize))
            }
            0x002C => { // WM_MEASUREITEM
                let mis = unsafe { &mut *(lparam.0 as *mut MEASUREITEMSTRUCT) };
                mis.itemHeight = self.s(28) as u32;
                return Some(LRESULT(1));
            }
            WM_DRAWITEM => {
                const ODT_COMBOBOX: u32 = 3; // winuser.h; not surfaced by the windows crate
                let dis = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
                if dis.CtlType.0 == ODT_COMBOBOX {
                    controls::draw_combo(dis, self.font, false);
                    return Some(LRESULT(1));
                }
                let id = dis.CtlID as i32;
                let kind = if id == ID_SAVE {
                    ButtonKind::Accent
                } else if id == ID_SHOW_PILL || id == ID_GRAPH_BOLD {
                    let on = if id == ID_SHOW_PILL {
                        self.show_pill_sel
                    } else {
                        self.bold_sel
                    };
                    if on {
                        ButtonKind::Accent
                    } else {
                        ButtonKind::Normal
                    }
                } else if id == ID_UI_SMALL || id == ID_UI_MEDIUM || id == ID_UI_LARGE {
                    let idx = match id {
                        ID_UI_SMALL => 0,
                        ID_UI_MEDIUM => 1,
                        _ => 2,
                    };
                    if idx == self.ui_size_sel {
                        ButtonKind::Accent
                    } else {
                        ButtonKind::Normal
                    }
                } else {
                    ButtonKind::Normal
                };
                let text = controls::get_text(dis.hwndItem);
                let is_primary = id == ID_SAVE;
                let is_selected = if id == ID_SHOW_PILL || id == ID_GRAPH_BOLD {
                    if id == ID_SHOW_PILL {
                        self.show_pill_sel
                    } else {
                        self.bold_sel
                    }
                } else if id == ID_UI_SMALL || id == ID_UI_MEDIUM || id == ID_UI_LARGE {
                    let idx = match id {
                        ID_UI_SMALL => 0,
                        ID_UI_MEDIUM => 1,
                        _ => 2,
                    };
                    idx == self.ui_size_sel
                } else {
                    false
                };
                controls::draw_button(dis, &text, self.font, kind, false, is_primary, is_selected);
                Some(LRESULT(1))
            }
            WM_APP_REBUILD => {
                self.rebuild_for_ui_size();
                self.show_saved_tick();
                Some(LRESULT(0))
            }
            WM_COMMAND => {
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                // Any edit/selection invalidates the "Saved" indicator. Only BN_CLICKED (0)
                // button notifications may change dialog state; focus/edit notifications are
                // ignored so they cannot flip a toggle.
                if id != ID_SAVE {
                    self.clear_saved_tick();
                }
                if code != 0 {
                    return Some(LRESULT(0));
                }
                match id {
                    ID_SAVE => self.save(),
                    ID_CANCEL => self.finish(SettingsResult::Cancel),
                    ID_UI_SMALL => {
                        self.ui_size_sel = 0;
                        self.refresh_toggle_paints();
                    }
                    ID_UI_MEDIUM => {
                        self.ui_size_sel = 1;
                        self.refresh_toggle_paints();
                    }
                    ID_UI_LARGE => {
                        self.ui_size_sel = 2;
                        self.refresh_toggle_paints();
                    }
                    ID_SHOW_PILL => {
                        self.show_pill_sel = !self.show_pill_sel;
                        unsafe {
                            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(self.item(ID_SHOW_PILL)), None, false);
                        }
                    }
                    ID_GRAPH_BOLD => {
                        self.bold_sel = !self.bold_sel;
                        unsafe {
                            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(self.item(ID_GRAPH_BOLD)), None, false);
                        }
                    }
                    _ => {}
                }
                Some(LRESULT(0))
            }
            WM_CLOSE => {
                self.finish(SettingsResult::Cancel);
                Some(LRESULT(0))
            }
            WM_KEYDOWN => {
                if wparam.0 == VK_ESCAPE.0 as usize {
                    self.finish(SettingsResult::Cancel);
                }
                Some(LRESULT(0))
            }
            _ => None,
        }
    }
}

fn ctl_color_of(argb: u32) -> windows::Win32::Foundation::COLORREF {
    controls::colorref(argb)
}
