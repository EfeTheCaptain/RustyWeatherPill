//! Safe RAII wrappers over the GDI+ flat API — the same renderer the C# build uses
//! (System.Drawing is a thin layer over these calls), so painting ports 1:1 and
//! Arabic/Urdu shaping matches. All GDI+ unsafe lives here.

#![allow(clippy::too_many_arguments)]

use std::sync::Once;
use windows::Win32::Graphics::Gdi::HDC;
use windows::Win32::Graphics::GdiPlus::*;

static INIT: Once = Once::new();

/// Process-wide GDI+ startup (never shut down; the OS reclaims at exit).
pub fn init() {
    INIT.call_once(|| unsafe {
        let mut token = 0usize;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let mut output = GdiplusStartupOutput::default();
        let _ = GdiplusStartup(&mut token, &input, &mut output);
    });
}

pub struct Bitmap(pub *mut GpBitmap);

impl Bitmap {
    pub fn new(w: i32, h: i32) -> Self {
        init();
        let mut bmp: *mut GpBitmap = std::ptr::null_mut();
        unsafe {
            // PixelFormat32bppARGB = 0x26200A
            let _ = GdipCreateBitmapFromScan0(w.max(1), h.max(1), 0, 0x26200A, None, &mut bmp);
        }
        Self(bmp)
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { GdipDisposeImage(self.0 as *mut GpImage) };
        }
    }
}

pub struct Graphics(pub *mut GpGraphics);

impl Graphics {
    pub fn from_bitmap(bmp: &Bitmap) -> Self {
        let mut g: *mut GpGraphics = std::ptr::null_mut();
        unsafe {
            let _ = GdipGetImageGraphicsContext(bmp.0 as *mut GpImage, &mut g);
            let _ = GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            let _ = GdipSetTextRenderingHint(g, TextRenderingHintClearTypeGridFit);
        }
        Self(g)
    }

    pub fn from_hdc(hdc: HDC) -> Self {
        init();
        let mut g: *mut GpGraphics = std::ptr::null_mut();
        unsafe {
            let _ = GdipCreateFromHDC(hdc, &mut g);
        }
        Self(g)
    }

    pub fn clear(&self, color: u32) {
        unsafe {
            let _ = GdipGraphicsClear(self.0, color);
        }
    }

    pub fn fill_ellipse(&self, brush: &SolidBrush, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            let _ = GdipFillEllipse(self.0, brush.0 as *mut GpBrush, x, y, w, h);
        }
    }

    pub fn fill_rect(&self, brush: &SolidBrush, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            let _ = GdipFillRectangle(self.0, brush.0 as *mut GpBrush, x, y, w, h);
        }
    }

    pub fn draw_string(&self, s: &str, font: &Font, brush: &SolidBrush, rect: RectF, fmt: &StringFormat) {
        let wide: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let _ = GdipDrawString(
                self.0,
                windows::core::PCWSTR(wide.as_ptr()),
                wide.len() as i32,
                font.0,
                &rect,
                fmt.0,
                brush.0 as *mut GpBrush,
            );
        }
    }

    pub fn flush(&self) {
        unsafe {
            let _ = GdipFlush(self.0, FlushIntention(0));
        }
    }

    pub fn measure_string(&self, s: &str, font: &Font) -> (f32, f32) {
        let wide: Vec<u16> = s.encode_utf16().collect();
        let layout = RectF {
            X: 0.0,
            Y: 0.0,
            Width: 100_000.0,
            Height: 100_000.0,
        };
        let mut out = RectF::default();
        unsafe {
            let _ = GdipMeasureString(
                self.0,
                windows::core::PCWSTR(wide.as_ptr()),
                wide.len() as i32,
                font.0,
                &layout,
                std::ptr::null(),
                &mut out,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
        }
        (out.Width, out.Height)
    }

    /// Blit a bitmap 1:1 at (x, y) — DrawImageUnscaled equivalent.
    pub fn draw_bitmap(&self, bmp: &Bitmap, x: i32, y: i32) {
        unsafe {
            let mut w = 0.0f32;
            let mut h = 0.0f32;
            let _ = GdipGetImageDimension(bmp.0 as *mut GpImage, &mut w, &mut h);
            let _ = GdipDrawImageRectI(self.0, bmp.0 as *mut GpImage, x, y, w as i32, h as i32);
        }
    }
}

impl Drop for Graphics {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { GdipDeleteGraphics(self.0) };
        }
    }
}

pub struct SolidBrush(pub *mut GpSolidFill);

impl SolidBrush {
    pub fn new(argb: u32) -> Self {
        let mut b: *mut GpSolidFill = std::ptr::null_mut();
        unsafe {
            let _ = GdipCreateSolidFill(argb, &mut b);
        }
        Self(b)
    }
}

impl Drop for SolidBrush {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { GdipDeleteBrush(self.0 as *mut GpBrush) };
        }
    }
}

pub struct Pen(pub *mut GpPen);

impl Pen {
    pub fn new(argb: u32, width: f32) -> Self {
        init();
        let mut p: *mut GpPen = std::ptr::null_mut();
        unsafe {
            // Unit 2 = UnitPixel (matches C# `new Pen(color, width)`)
            let _ = GdipCreatePen1(argb, width, Unit(2), &mut p);
        }
        Self(p)
    }
}

impl Drop for Pen {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { GdipDeletePen(self.0) };
        }
    }
}

impl Graphics {
    pub fn draw_line(&self, pen: &Pen, x1: f32, y1: f32, x2: f32, y2: f32) {
        unsafe {
            let _ = GdipDrawLine(self.0, pen.0, x1, y1, x2, y2);
        }
    }

    /// Polyline like C# Graphics.DrawLines (LineJoin default; C# sets Round on the temp pen).
    pub fn set_pen_join_round(&self, pen: &Pen) {
        unsafe {
            let _ = GdipSetPenLineJoin(pen.0, LineJoinRound);
        }
    }

    pub fn draw_lines(&self, pen: &Pen, pts: &[PointF]) {
        unsafe {
            let _ = GdipDrawLines(self.0, pen.0, pts.as_ptr(), pts.len() as i32);
        }
    }

    pub fn fill_polygon(&self, brush: &SolidBrush, pts: &[PointF]) {
        unsafe {
            let _ = GdipFillPolygon(
                self.0,
                brush.0 as *mut GpBrush,
                pts.as_ptr(),
                pts.len() as i32,
                FillMode(0),
            );
        }
    }

    pub fn draw_ellipse(&self, pen: &Pen, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            let _ = GdipDrawEllipse(self.0, pen.0, x, y, w, h);
        }
    }

    /// Rounded-rect fill via a GraphicsPath of four arcs (port of the C# FillRounded helper).
    pub fn fill_rounded(&self, brush: &SolidBrush, r: RectF, radius: f32) {
        let d = radius * 2.0;
        unsafe {
            let mut path: *mut GpPath = std::ptr::null_mut();
            // FillModeAlternate = 0
            if GdipCreatePath(FillMode(0), &mut path) != Ok || path.is_null() {
                return;
            }
            let _ = GdipAddPathArc(path, r.X, r.Y, d, d, 180.0, 90.0);
            let _ = GdipAddPathArc(path, r.X + r.Width - d, r.Y, d, d, 270.0, 90.0);
            let _ = GdipAddPathArc(path, r.X + r.Width - d, r.Y + r.Height - d, d, d, 0.0, 90.0);
            let _ = GdipAddPathArc(path, r.X, r.Y + r.Height - d, d, d, 90.0, 90.0);
            let _ = GdipClosePathFigure(path);
            let _ = GdipFillPath(self.0, brush.0 as *mut GpBrush, path);
            let _ = GdipDeletePath(path);
        }
    }
}

pub const STYLE_REGULAR: i32 = 0;
pub const STYLE_BOLD: i32 = 1;

pub struct Font(pub *mut GpFont);

impl Font {
    /// Pixel-unit font like the C# `new Font(family, px, style, GraphicsUnit.Pixel)`;
    /// unknown family falls back to the generic sans-serif (Segoe UI-ish).
    pub fn new(family: &str, px: f32, style: i32) -> Self {
        init();
        let wide: Vec<u16> = family.encode_utf16().chain(std::iter::once(0)).collect();
        let mut fam: *mut GpFontFamily = std::ptr::null_mut();
        unsafe {
            let status =
                GdipCreateFontFamilyFromName(windows::core::PCWSTR(wide.as_ptr()), std::ptr::null_mut(), &mut fam);
            if status != Ok || fam.is_null() {
                let _ = GdipGetGenericFontFamilySansSerif(&mut fam);
            }
            let mut font: *mut GpFont = std::ptr::null_mut();
            // Unit 2 = UnitPixel
            let _ = GdipCreateFont(fam, px, style, Unit(2), &mut font);
            let _ = GdipDeleteFontFamily(fam);
            Self(font)
        }
    }

    /// Point-unit font like the C# `new Font(family, pt, style)` default.
    pub fn new_pt(family: &str, pt: f32, style: i32) -> Self {
        init();
        let wide: Vec<u16> = family.encode_utf16().chain(std::iter::once(0)).collect();
        let mut fam: *mut GpFontFamily = std::ptr::null_mut();
        unsafe {
            let status =
                GdipCreateFontFamilyFromName(windows::core::PCWSTR(wide.as_ptr()), std::ptr::null_mut(), &mut fam);
            if status != Ok || fam.is_null() {
                let _ = GdipGetGenericFontFamilySansSerif(&mut fam);
            }
            let mut font: *mut GpFont = std::ptr::null_mut();
            // Unit 3 = UnitPoint
            let _ = GdipCreateFont(fam, pt, style, Unit(3), &mut font);
            let _ = GdipDeleteFontFamily(fam);
            Self(font)
        }
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { GdipDeleteFont(self.0) };
        }
    }
}

pub fn rectf(x: f32, y: f32, w: f32, h: f32) -> RectF {
    RectF { X: x, Y: y, Width: w, Height: h }
}

pub const ALIGN_NEAR: StringAlignment = StringAlignmentNear;
pub const ALIGN_CENTER: StringAlignment = StringAlignmentCenter;
pub const ALIGN_FAR: StringAlignment = StringAlignmentFar;

pub struct StringFormat(pub *mut GpStringFormat);

impl StringFormat {
    pub fn new(align: StringAlignment, line_align: StringAlignment) -> Self {
        init();
        let mut f: *mut GpStringFormat = std::ptr::null_mut();
        unsafe {
            let _ = GdipCreateStringFormat(0, 0, &mut f);
            let _ = GdipSetStringFormatAlign(f, align);
            let _ = GdipSetStringFormatLineAlign(f, line_align);
        }
        Self(f)
    }

    /// No-wrap format with ellipsis trimming: keeps the text on one line (SPEC 3.5).
    pub fn new_no_wrap_ellipsis() -> Self {
        init();
        let mut f: *mut GpStringFormat = std::ptr::null_mut();
        unsafe {
            let _ = GdipCreateStringFormat(0, 0, &mut f);
            let _ = GdipSetStringFormatAlign(f, ALIGN_NEAR);
            let _ = GdipSetStringFormatLineAlign(f, ALIGN_NEAR);
            // StringFormatFlagsNoWrap = 4096; StringTrimmingEllipsisCharacter = 3.
            let _ = GdipSetStringFormatFlags(f, 4096);
            let _ = GdipSetStringFormatTrimming(f, StringTrimmingEllipsisCharacter);
        }
        Self(f)
    }

    /// Centered no-wrap format with ellipsis trimming: both aligns CENTER (SPEC 3.3).
    pub fn new_center_no_wrap_ellipsis() -> Self {
        init();
        let mut f: *mut GpStringFormat = std::ptr::null_mut();
        unsafe {
            let _ = GdipCreateStringFormat(0, 0, &mut f);
            let _ = GdipSetStringFormatAlign(f, ALIGN_CENTER);
            let _ = GdipSetStringFormatLineAlign(f, ALIGN_CENTER);
            // StringFormatFlagsNoWrap = 4096; StringTrimmingEllipsisCharacter = 3.
            let _ = GdipSetStringFormatFlags(f, 4096);
            let _ = GdipSetStringFormatTrimming(f, StringTrimmingEllipsisCharacter);
        }
        Self(f)
    }
}

impl Drop for StringFormat {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { GdipDeleteStringFormat(self.0) };
        }
    }
}

// M9 wires this
#[allow(dead_code)]
pub struct LayeredSurface {
    hdc: HDC,
    dib: windows::Win32::Graphics::Gdi::HGDIOBJ,
    old: windows::Win32::Graphics::Gdi::HGDIOBJ,
    bmp: *mut GpBitmap,
    bits: *mut u8,
    w: i32,
    h: i32,
}

#[allow(dead_code)]
impl LayeredSurface {
    pub fn new(w: i32, h: i32) -> Self {
        use std::ffi::c_void;
        use windows::Win32::Graphics::Gdi::*;
        let w = w.max(1);
        let h = h.max(1);
        unsafe {
            let hdc = CreateCompatibleDC(None);
            let hdr = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            };
            let bmi = BITMAPINFO { bmiHeader: hdr, ..Default::default() };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let dib: HGDIOBJ = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                .expect("CreateDIBSection")
                .into();
            let old = SelectObject(hdc, dib.into());
            let mut bmp: *mut GpBitmap = std::ptr::null_mut();
            // PARGB 32bpp: GDI+ writes premultiplied and ULW expects premultiplied; no manual pass.
            let fmt: i32 = 0x000E_200B; // PixelFormat32bppPARGB
            let _ = GdipCreateBitmapFromScan0(w, h, w * 4, fmt, Some(bits as *const u8), &mut bmp);
            Self { hdc, dib, old, bmp, bits: bits as *mut u8, w, h }
        }
    }

    pub fn graphics(&self) -> Graphics {
        let mut g: *mut GpGraphics = std::ptr::null_mut();
        unsafe {
            let _ = GdipGetImageGraphicsContext(self.bmp as *mut GpImage, &mut g);
            let _ = GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            let _ = GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
        }
        Graphics(g)
    }

    pub fn width(&self) -> i32 {
        self.w
    }
    pub fn height(&self) -> i32 {
        self.h
    }

    pub fn present(&self, hwnd: windows::Win32::Foundation::HWND) {
        use windows::Win32::Foundation::{COLORREF, POINT, RECT, SIZE};
        use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, ULW_ALPHA, UpdateLayeredWindow};
        unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(hwnd, &mut r);
            let dst = POINT { x: r.left, y: r.top };
            let size = SIZE { cx: self.w, cy: self.h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let ulw = UpdateLayeredWindow(
                hwnd,
                None,
                Some(&dst),
                Some(&size),
                Some(self.hdc),
                Some(&src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            if ulw.is_err() {
                let gle = windows::Win32::Foundation::GetLastError().0;
                log_ulw_failure(hwnd, self.w, self.h, gle);
            }
        }
    }

}

/// One-line append to %LOCALAPPDATA%\WeatherPill\debug.log (same LOCALAPPDATA
/// app-data pattern as config.rs, fallback "."). Never panics.
fn log_ulw_failure(hwnd: windows::Win32::Foundation::HWND, w: i32, h: i32, get_last_error: u32) {
    use std::io::Write;
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let dir = base.join("WeatherPill");
    let _ = std::fs::create_dir_all(&dir);
    if let std::result::Result::Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("debug.log"))
    {
        let _ = writeln!(
            f,
            "UpdateLayeredWindow failed: GetLastError={get_last_error} hwnd={hwnd:?} size={w}x{h}"
        );
    }
}

impl Drop for LayeredSurface {
    fn drop(&mut self) {
        use windows::Win32::Graphics::Gdi::*;
        unsafe {
            if !self.bmp.is_null() {
                let _ = GdipDisposeImage(self.bmp as *mut GpImage);
            }
            let _ = SelectObject(self.hdc, self.old);
            let _ = DeleteObject(self.dib.into());
            let _ = DeleteDC(self.hdc);
        }
    }
}
