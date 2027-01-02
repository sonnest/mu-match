//! Vẽ bằng GDI+ có sẵn trong Windows, rồi đưa hình lên cửa sổ trong suốt.
use std::{ffi::c_void, path::Path, ptr::null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

type P = *mut c_void;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

#[link(name = "gdiplus")]
unsafe extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const c_void, output: P) -> i32;
    fn GdipCreateBitmapFromFile(name: *const u16, out: *mut P) -> i32;
    fn GdipCreateBitmapFromScan0(w: i32, h: i32, stride: i32, format: i32, bits: *mut u8, out: *mut P) -> i32;
    fn GdipCreateHICONFromBitmap(b: P, out: *mut HICON) -> i32;
    fn GdipSaveImageToFile(i: P, name: *const u16, encoder: *const c_void, p: P) -> i32;
    fn GdipDisposeImage(i: P) -> i32;
    fn GdipGetImageWidth(i: P, out: *mut u32) -> i32;
    fn GdipGetImageHeight(i: P, out: *mut u32) -> i32;
    fn GdipGetImageGraphicsContext(i: P, out: *mut P) -> i32;
    fn GdipDeleteGraphics(g: P) -> i32;
    fn GdipSetSmoothingMode(g: P, m: i32) -> i32;
    fn GdipSetInterpolationMode(g: P, m: i32) -> i32;
    fn GdipSetPixelOffsetMode(g: P, m: i32) -> i32;
    fn GdipSetTextRenderingHint(g: P, m: i32) -> i32;
    fn GdipDrawImageRectRect(g: P, i: P, dx: f32, dy: f32, dw: f32, dh: f32, sx: f32, sy: f32, sw: f32, sh: f32, unit: i32, attributes: P, callback: P, data: P) -> i32;
    fn GdipCreateSolidFill(color: u32, out: *mut P) -> i32;
    fn GdipCreateLineBrushFromRect(r: *const R, from: u32, to: u32, mode: i32, wrap: i32, out: *mut P) -> i32;
    fn GdipAddPathPolygon(p: P, points: *const [f32; 2], n: i32) -> i32;
    fn GdipCreateTexture(i: P, wrap: i32, out: *mut P) -> i32;
    fn GdipDeleteBrush(b: P) -> i32;
    fn GdipFillRectangle(g: P, b: P, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipCreatePath(mode: i32, out: *mut P) -> i32;
    fn GdipAddPathArc(p: P, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
    fn GdipClosePathFigure(p: P) -> i32;
    fn GdipFillPath(g: P, b: P, p: P) -> i32;
    fn GdipDeletePath(p: P) -> i32;
    fn GdipCreateFontFamilyFromName(name: *const u16, collection: P, out: *mut P) -> i32;
    fn GdipDeleteFontFamily(f: P) -> i32;
    fn GdipCreateFont(family: P, size: f32, style: i32, unit: i32, out: *mut P) -> i32;
    fn GdipDeleteFont(f: P) -> i32;
    fn GdipCreateStringFormat(flags: i32, lang: u16, out: *mut P) -> i32;
    fn GdipSetStringFormatTrimming(f: P, t: i32) -> i32;
    fn GdipSetStringFormatAlign(f: P, a: i32) -> i32;
    fn GdipDeleteStringFormat(f: P) -> i32;
    fn GdipMeasureString(g: P, s: *const u16, n: i32, font: P, area: *const R, f: P, out: *mut R, chars: *mut i32, lines: *mut i32) -> i32;
    fn GdipSetClipRect(g: P, x: f32, y: f32, w: f32, h: f32, mode: i32) -> i32;
    fn GdipResetClip(g: P) -> i32;
    #[cfg(test)]
    fn GdipBitmapGetPixel(b: P, x: i32, y: i32, color: *mut u32) -> i32;
    fn GdipDrawString(g: P, s: *const u16, n: i32, font: P, area: *const R, f: P, brush: P) -> i32;
}

const PARGB: i32 = 0xE200B;

pub fn start() {
    #[repr(C)]
    struct Input { version: u32, callback: P, no_thread: i32, no_codecs: i32 }
    let mut token = 0;
    unsafe { GdiplusStartup(&mut token, &Input { version: 1, callback: null_mut(), no_thread: 0, no_codecs: 0 } as *const Input as *const c_void, null_mut()) };
}

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().chain([0]).collect()
}

pub struct Picture { image: P, g: P, pub w: i32, pub h: i32 }

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            if !self.g.is_null() { GdipDeleteGraphics(self.g); }
            GdipDisposeImage(self.image);
        }
    }
}

impl Picture {
    pub fn open(path: &Path) -> Option<Picture> {
        let (mut image, mut w, mut h) = (null_mut(), 0, 0);
        unsafe {
            if !path.exists() || GdipCreateBitmapFromFile(wide(path.as_os_str()).as_ptr(), &mut image) != 0 { return None; }
            GdipGetImageWidth(image, &mut w);
            GdipGetImageHeight(image, &mut h);
        }
        let p = Picture { image, g: null_mut(), w: w as i32, h: h as i32 };
        if w == 0 || h == 0 { None } else { Some(p) }
    }

    pub fn new(w: i32, h: i32) -> Picture { Self::over(w, h, null_mut()) }

    fn over(w: i32, h: i32, bits: *mut u8) -> Picture {
        let (mut image, mut g) = (null_mut(), null_mut());
        unsafe {
            GdipCreateBitmapFromScan0(w, h, if bits.is_null() { 0 } else { w * 4 }, PARGB, bits, &mut image);
            GdipGetImageGraphicsContext(image, &mut g);
            GdipSetSmoothingMode(g, 4);
            GdipSetInterpolationMode(g, 7);
            GdipSetPixelOffsetMode(g, 4);
            GdipSetTextRenderingHint(g, 4);
        }
        Picture { image, g, w, h }
    }

    pub fn fill(&self, r: R, color: u32) {
        let mut b = null_mut();
        unsafe { GdipCreateSolidFill(color, &mut b); GdipFillRectangle(self.g, b, r.x, r.y, r.w, r.h); GdipDeleteBrush(b); }
    }

    /// Chuyển màu chéo từ góc trái trên xuống phải dưới.
    pub fn shade(&self, r: R, from: u32, to: u32) {
        let mut b = null_mut();
        unsafe { GdipCreateLineBrushFromRect(&r, from, to, 2, 3, &mut b); GdipFillRectangle(self.g, b, r.x, r.y, r.w, r.h); GdipDeleteBrush(b); }
    }

    /// Hình viên thuốc: hai đầu tròn hết cỡ.
    pub fn capsule(&self, r: R, color: u32) {
        let (mut path, mut b) = (null_mut(), null_mut());
        unsafe {
            GdipCreatePath(0, &mut path);
            GdipAddPathArc(path, r.x, r.y, r.h, r.h, 90.0, 180.0);
            GdipAddPathArc(path, r.x + r.w - r.h, r.y, r.h, r.h, 270.0, 180.0);
            GdipClosePathFigure(path);
            GdipCreateSolidFill(color, &mut b);
            GdipFillPath(self.g, b, path);
            GdipDeleteBrush(b); GdipDeletePath(path);
        }
    }

    /// Tô các hình nhiều cạnh vẽ trong ô 100 x 100, kéo cho vừa khung; hình nằm trong hình khác thì thành lỗ.
    pub fn shape(&self, parts: &[&[[f32; 2]]], r: R, color: u32) {
        let (mut path, mut b) = (null_mut(), null_mut());
        unsafe {
            GdipCreatePath(0, &mut path);
            for part in parts {
                let points: Vec<[f32; 2]> = part.iter().map(|p| [r.x + p[0] * r.w / 100.0, r.y + p[1] * r.h / 100.0]).collect();
                GdipAddPathPolygon(path, points.as_ptr(), points.len() as i32);
            }
            GdipCreateSolidFill(color, &mut b);
            GdipFillPath(self.g, b, path);
            GdipDeleteBrush(b); GdipDeletePath(path);
        }
    }

    /// Nằm gọn trong khung, giữ tỉ lệ.
    pub fn contain(&self, p: &Picture, r: R) { self.contain_part(p, [0.0, 0.0, 1.0, 1.0], r); }

    /// Như trên, nhưng chỉ lấy một phần của hình (trái, trên, rộng, cao; cả hình là 1).
    pub fn contain_part(&self, p: &Picture, part: [f32; 4], r: R) {
        let from = R { x: part[0] * p.w as f32, y: part[1] * p.h as f32, w: part[2] * p.w as f32, h: part[3] * p.h as f32 };
        let k = (r.w / from.w).min(r.h / from.h);
        let (w, h) = (from.w * k, from.h * k);
        self.image(p, R { x: r.x + (r.w - w) / 2.0, y: r.y + (r.h - h) / 2.0, w, h }, from);
    }

    fn image(&self, p: &Picture, to: R, from: R) {
        unsafe { GdipDrawImageRectRect(self.g, p.image, to.x, to.y, to.w, to.h, from.x, from.y, from.w, from.h, 2, null_mut(), null_mut(), null_mut()) };
    }

    fn with_font(&self, size: f32, strong: bool, right: bool, act: impl FnOnce(P, P)) {
        let name = wide(std::ffi::OsStr::new(if strong { "Segoe UI Semibold" } else { "Segoe UI" }));
        let (mut family, mut font, mut format) = (null_mut(), null_mut(), null_mut());
        unsafe {
            GdipCreateFontFamilyFromName(name.as_ptr(), null_mut(), &mut family);
            GdipCreateFont(family, size, 0, 2, &mut font);
            GdipCreateStringFormat(0x1000 | 0x4000, 0, &mut format); // một dòng, không cắt nét
            GdipSetStringFormatTrimming(format, 3); // dài quá thì …
            GdipSetStringFormatAlign(format, if right { 2 } else { 0 });
            act(font, format);
            GdipDeleteStringFormat(format); GdipDeleteFont(font); GdipDeleteFontFamily(family);
        }
    }

    pub fn measure(&self, s: &str, size: f32, strong: bool) -> f32 {
        let t: Vec<u16> = s.encode_utf16().collect();
        let (mut out, area) = (R::default(), R { x: 0.0, y: 0.0, w: 4000.0, h: 200.0 });
        self.with_font(size, strong, false, |font, format| unsafe { GdipMeasureString(self.g, t.as_ptr(), t.len() as i32, font, &area, format, &mut out, null_mut(), null_mut()); });
        out.w.ceil()
    }

    pub fn text(&self, s: &str, size: f32, strong: bool, color: u32, area: R, right: bool) {
        let t: Vec<u16> = s.encode_utf16().collect();
        let mut b = null_mut();
        self.with_font(size, strong, right, |font, format| unsafe {
            GdipCreateSolidFill(color, &mut b);
            GdipDrawString(self.g, t.as_ptr(), t.len() as i32, font, &area, format, b);
            GdipDeleteBrush(b);
        });
    }

    /// Chỉ phần nằm trong khung mới hiện ra.
    pub fn within(&self, r: R, act: impl FnOnce()) {
        unsafe { GdipSetClipRect(self.g, r.x, r.y, r.w, r.h, 0) };
        act();
        unsafe { GdipResetClip(self.g) };
    }

    #[cfg(test)]
    pub fn pixel(&self, x: i32, y: i32) -> u32 {
        let mut color = 0;
        unsafe { GdipBitmapGetPixel(self.image, x, y, &mut color) };
        color
    }

    fn rounded(&self, source: &Picture, radius: f32) {
        let (w, h, d) = (self.w as f32, self.h as f32, radius * 2.0);
        let (mut path, mut brush) = (null_mut(), null_mut());
        unsafe {
            GdipCreatePath(0, &mut path);
            GdipAddPathArc(path, 0.0, 0.0, d, d, 180.0, 90.0);
            GdipAddPathArc(path, w - d, 0.0, d, d, 270.0, 90.0);
            GdipAddPathArc(path, w - d, h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(path, 0.0, h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(path);
            GdipCreateTexture(source.image, 0, &mut brush);
            GdipFillPath(self.g, brush, path);
            GdipDeleteBrush(brush); GdipDeletePath(path);
        }
    }

    pub fn save(&self, path: &Path, radius: f32) {
        let png: [u8; 16] = [0x06, 0xF4, 0x7C, 0x55, 0x04, 0x1A, 0xD3, 0x11, 0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E];
        let out = Picture::new(self.w, self.h);
        out.rounded(self, radius);
        unsafe { GdipSaveImageToFile(out.image, wide(path.as_os_str()).as_ptr(), png.as_ptr() as *const c_void, null_mut()) };
    }

    pub fn icon(&self) -> HICON {
        let mut out = null_mut();
        let p = Picture::new(32, 32);
        p.contain(self, R { x: 0.0, y: 0.0, w: 32.0, h: 32.0 });
        unsafe { GdipCreateHICONFromBitmap(p.image, &mut out) };
        out
    }

    /// Đưa hình, bo góc, lên cửa sổ ở (x, y).
    pub fn show(&self, window: HWND, x: i32, y: i32, radius: f32) {
        unsafe {
            let screen = GetDC(null_mut());
            let memory = CreateCompatibleDC(screen);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: self.w, biHeight: -self.h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bits = null_mut();
            let dib = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if !dib.is_null() {
                let out = Picture::over(self.w, self.h, bits as *mut u8);
                out.rounded(self, radius);
                drop(out);
                let before = SelectObject(memory, dib);
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                UpdateLayeredWindow(window, screen, &POINT { x, y }, &SIZE { cx: self.w, cy: self.h }, memory, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA);
                SelectObject(memory, before);
                DeleteObject(dib);
            }
            DeleteDC(memory);
            ReleaseDC(null_mut(), screen);
        }
    }
}
