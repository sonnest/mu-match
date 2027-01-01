//! MU Match: viên thuốc nhỏ ở góc phải trên màn hình nền, nằm sau mọi app, báo trận Manchester United sắp tới.
//! Lịch và logo lấy từ dữ liệu công khai của ESPN. Không tài khoản, không tốn tiền, không dùng AI.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod draw;
mod fetch;
mod words;

use draw::{Picture, R};
use std::{fs, mem::zeroed, path::PathBuf, process::{Child, Command}, ptr::{null, null_mut}, time::{SystemTime, UNIX_EPOCH}};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Registry::*, Threading::CreateMutexW},
        UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};
use words::Match;

const TICK: usize = 1;
const HOVER: usize = 2;
const TRAY: u32 = WM_APP + 1;
const QUIT: u32 = WM_APP + 2;
const MARGIN: f32 = 16.0;

const WHITE: u32 = 0xFFF4F5F7;
const SOFT: u32 = 0xFFF3D3D0;
const RED: u32 = 0xFFC8171E;
const DEEP: u32 = 0xFF5E060B;
const SHADOW: u32 = 0x59200003;

#[derive(Default)]
struct Settings { right: Option<i32>, top: Option<i32>, hidden: bool }

struct App {
    folder: PathBuf,
    settings: Settings,
    fetched: i64,
    matches: Vec<Match>,
    pill: HWND,
    panel: HWND,
    tray: HICON,
    tray_is_logo: bool,
    picture: Option<Picture>,
    drawn: String,
    version: u32,
    job: Option<Child>,
    next_fetch: i64,
    hover: bool,
    quitting: bool,
    taskbar_created: u32,
}

static mut APP: *mut App = null_mut();
/// Chỉ một luồng giao diện dùng.
fn app() -> &'static mut App { unsafe { &mut *APP } }

fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }
fn scale() -> f32 { unsafe { GetDpiForSystem() as f32 / 96.0 } }
fn to_wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

impl App {
    fn new() -> App {
        let exe = std::env::current_exe().unwrap_or_default();
        let here = exe.parent().map(PathBuf::from).unwrap_or_default();
        // Bộ công cụ để chung một chỗ: bin\mu-match chứa app, data\mu-match chứa dữ liệu. Còn lại thì cạnh app.
        let shared = here.join("..").join("..").join("data");
        let folder = if here.ends_with(r"bin\mu-match") && shared.is_dir() { shared.join("mu-match") } else { here.join("data") };
        let _ = fs::create_dir_all(&folder);
        let mut settings = Settings::default();
        for (key, value) in fs::read_to_string(folder.join("cai-dat.txt")).unwrap_or_default().lines().filter_map(|l| l.split_once('=')) {
            match key {
                "phai" => settings.right = value.parse().ok(),
                "tren" => settings.top = value.parse().ok(),
                "an" => settings.hidden = value == "1",
                _ => {}
            }
        }
        let (fetched, matches) = fetch::load(&folder);
        App { folder, settings, fetched, matches, pill: null_mut(), panel: null_mut(), tray: null_mut(), tray_is_logo: false, picture: None, drawn: String::new(), version: 0, job: None, next_fetch: 0, hover: false, quitting: false, taskbar_created: 0 }
    }

    fn save(&self) {
        let s = &self.settings;
        let mut text = format!("an={}\n", s.hidden as u8);
        if let (Some(r), Some(t)) = (s.right, s.top) { text += &format!("phai={r}\ntren={t}\n"); }
        let _ = fs::write(self.folder.join("cai-dat.txt"), text);
    }

    fn next(&self, now: i64) -> Option<&Match> { self.matches.iter().find(|m| !m.over(now)) }
    fn logo(&self, id: &str) -> Option<Picture> { Picture::open(&self.folder.join("logo").join(format!("{}.png", fetch::safe_name(id)))) }

    /// Tên trận, còn bao lâu, ngày giờ. Giải thì đã có logo ở đầu thanh; giải chưa có logo mới ghi chữ.
    fn words(&self, now: i64) -> [String; 3] {
        match self.next(now) {
            Some(m) => [m.title(), m.left(now), if m.league_logo().is_some() { m.when() } else { format!("{}, {}", m.league_vi(), m.when()) }],
            None => [if self.fetched == 0 { "Đang lấy lịch MU" } else { "MU chưa có lịch trận tới" }.into(), String::new(), String::new()],
        }
    }

    /// Logo giải nằm giữa một hình tròn trắng. Giải chưa có logo thì dùng logo MU.
    fn league_disc(&self, p: &Picture, m: Option<&Match>, x: f32, y: f32, d: f32) {
        p.disc(x, y, d, 0xFFFFFFFF);
        let found = m.and_then(|m| m.league_logo()).and_then(|(id, part)| Some((self.logo(&format!("giai-{id}"))?, part)));
        let inner = |k: f32| R { x: x + d * (1.0 - k) / 2.0, y: y + d * (1.0 - k) / 2.0, w: d * k, h: d * k };
        match found {
            Some((logo, part)) => p.contain_part(&logo, part, inner(0.74)),
            None => if let Some(logo) = self.logo(fetch::TEAM) { p.contain(&logo, inner(0.8)) },
        }
    }

    /// Logo hai đội, đội nhà trước.
    fn crests(&self, m: &Match) -> [Option<Picture>; 2] {
        let (us, them) = (self.logo(fetch::TEAM), self.logo(&m.opponent_id));
        if m.home { [us, them] } else { [them, us] }
    }

    fn draw_pill(&self, now: i64, s: f32) -> Picture {
        let words = self.words(now);
        let m = self.next(now);
        let crests = m.map(|m| self.crests(m)).unwrap_or([None, None]);
        let ruler = Picture::new(1, 1);
        let wide = |i: usize, size: f32, strong: bool| if words[i].is_empty() { 0.0 } else { ruler.measure(&words[i], size * s, strong) };
        let (tall, disc, crest) = (48.0 * s, 38.0 * s, 26.0 * s);
        let edge = (tall - disc) / 2.0;
        let start = edge + disc + 12.0 * s;
        let title = wide(0, 17.0, true).min(250.0 * s);
        let slot = |c: &Option<Picture>| if c.is_some() { crest + 6.0 * s } else { 0.0 };
        let left = slot(&crests[0]) + title + slot(&crests[1]);
        let right = wide(1, 13.0, true).max(wide(2, 11.0, false));
        let gap = if right > 0.0 { 24.0 * s } else { 0.0 };

        let p = Picture::new((start + left + gap + right + 20.0 * s).ceil() as i32, tall.ceil() as i32);
        let w = p.w as f32;
        red_devil(&p, w, tall, start + left + gap * 0.5, s);
        self.league_disc(&p, m, edge, edge, disc);
        let middle = (tall - crest) / 2.0;
        if let Some(c) = &crests[0] { p.contain(c, R { x: start, y: middle, w: crest, h: crest }); }
        let x = start + slot(&crests[0]);
        p.text(&words[0], 17.0 * s, true, WHITE, R { x, y: (tall - 25.0 * s) / 2.0, w: title + 1.0, h: 25.0 * s }, false);
        if let Some(c) = &crests[1] { p.contain(c, R { x: x + title + 6.0 * s, y: middle, w: crest, h: crest }); }
        let end = R { x: start + left + gap - 1.0, y: 6.0 * s, w: right + 1.0, h: 19.0 * s };
        p.text(&words[1], 13.0 * s, true, WHITE, end, true);
        p.text(&words[2], 11.0 * s, false, SOFT, R { y: 25.0 * s, h: 17.0 * s, ..end }, true);
        p
    }

    /// Bảng hiện ra khi rê chuột vào: năm trận tới, đủ hai đội, giải, ngày giờ, còn bao lâu.
    fn draw_panel(&self, now: i64, s: f32) -> Option<Picture> {
        let list: Vec<&Match> = self.matches.iter().filter(|m| !m.over(now)).take(fetch::SHOWN).collect();
        if list.is_empty() { return None; }
        let (width, pad, row, disc, crest) = (400.0 * s, 16.0 * s, 48.0 * s, 32.0 * s, 17.0 * s);
        let p = Picture::new(width as i32, (pad * 0.5 + row * list.len() as f32 + 32.0 * s) as i32);
        red_devil(&p, width, p.h as f32, width * 0.5, s);
        for (i, m) in list.iter().enumerate() {
            let y = pad * 0.5 + row * i as f32;
            if i > 0 { p.fill(R { x: pad, y, w: width - pad * 2.0, h: 1.0 }, 0x26FFFFFF); }
            self.league_disc(&p, Some(m), pad, y + (row - disc) / 2.0, disc);
            let (start, title) = (pad + disc + 12.0 * s, m.title());
            let wide = p.measure(&title, 13.0 * s, true).min(155.0 * s);
            let crests = self.crests(m);
            let mut x = start;
            if let Some(c) = &crests[0] { p.contain(c, R { x, y: y + 6.0 * s, w: crest, h: crest }); x += crest + 5.0 * s; }
            p.text(&title, 13.0 * s, true, WHITE, R { x, y: y + 5.0 * s, w: wide + 1.0, h: 20.0 * s }, false);
            if let Some(c) = &crests[1] { p.contain(c, R { x: x + wide + 5.0 * s, y: y + 6.0 * s, w: crest, h: crest }); }
            p.text(m.league_vi(), 11.0 * s, false, SOFT, R { x: start, y: y + 25.0 * s, w: 180.0 * s, h: 17.0 * s }, false);
            let end = R { x: width - pad - 130.0 * s, y: y + 5.0 * s, w: 130.0 * s, h: 20.0 * s };
            p.text(&m.when(), 13.0 * s, true, WHITE, end, true);
            p.text(&m.left(now), 11.0 * s, false, SOFT, R { y: y + 25.0 * s, h: 17.0 * s, ..end }, true);
        }
        let (_, month, day, _, hour, minute) = words::vietnam(self.fetched);
        p.text(&format!("Giờ Việt Nam, lịch lấy từ ESPN lúc {hour:02}:{minute:02} ngày {day}/{month}"), 11.0 * s, false, SOFT, R { x: pad, y: p.h as f32 - 25.0 * s, w: width - pad * 2.0, h: 17.0 * s }, false);
        Some(p)
    }

    fn work_area() -> RECT {
        let mut r: RECT = unsafe { zeroed() };
        unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0) };
        r
    }

    fn position(&self, w: i32, h: i32) -> (i32, i32) {
        let (area, s) = (Self::work_area(), scale());
        let x = area.right - w - self.settings.right.unwrap_or((MARGIN * s) as i32);
        let y = area.top + self.settings.top.unwrap_or((MARGIN * s) as i32);
        // Đổi màn hình hay độ phân giải thì thanh vẫn nằm trong màn hình.
        let (left, top, vw, vh) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
        (x.min(left + vw - w).max(left), y.min(top + vh - h).max(top))
    }

    fn present(&self) {
        if let Some(p) = &self.picture {
            let (x, y) = self.position(p.w, p.h);
            p.show(self.pill, x, y, p.h as f32 / 2.0);
        }
    }

    fn refresh(&mut self) {
        let t = now();
        let key = format!("{:?}{}{}", self.words(t), self.version, scale());
        if key == self.drawn { return; }
        self.picture = Some(self.draw_pill(t, scale()));
        self.drawn = key;
        self.present();
        self.set_tray(NIM_MODIFY);
    }

    fn set_tray(&mut self, action: u32) {
        if !self.tray_is_logo {
            if let Some(logo) = self.logo("360") {
                self.tray = logo.icon();
                self.tray_is_logo = true;
            } else if self.tray.is_null() {
                self.tray = unsafe { LoadIconW(null_mut(), IDI_APPLICATION) };
            }
        }
        let words = self.words(now());
        let line = if words[1].is_empty() { words[0].clone() } else { format!("{}\n{}, {}", words[0], words[2], words[1]) };
        unsafe {
            let mut d: NOTIFYICONDATAW = zeroed();
            d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            d.hWnd = self.pill;
            d.uID = 1;
            d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            d.uCallbackMessage = TRAY;
            d.hIcon = self.tray;
            for (to, from) in d.szTip.iter_mut().take(127).zip(line.encode_utf16()) { *to = from; }
            if Shell_NotifyIconW(action, &d) == 0 && action == NIM_MODIFY { Shell_NotifyIconW(NIM_ADD, &d); }
        }
    }

    fn fetch(&mut self) {
        if self.job.is_some() { return; }
        self.job = std::env::current_exe().ok().and_then(|exe| Command::new(exe).arg("--lay").spawn().ok());
        self.next_fetch = now() + 300;
        unsafe { SetTimer(self.pill, TICK, 1000, None) };
    }

    fn tick(&mut self) {
        let t = now();
        if let Some(job) = &mut self.job {
            if let Ok(Some(status)) = job.try_wait() {
                self.job = None;
                if let Some(code @ (0 | 2)) = status.code() {
                    (self.fetched, self.matches) = fetch::load(&self.folder);
                    self.version += 1;
                    let soon = self.next(t).is_some_and(|m| m.at - t < 86400);
                    self.next_fetch = t + if soon || code == 2 { 1800 } else { 3 * 3600 };
                }
            }
        } else if t >= self.next_fetch || self.next_fetch > t + 4 * 3600 {
            self.fetch();
        }
        self.refresh();
        unsafe {
            if self.settings.hidden { ShowWindow(self.pill, SW_HIDE); self.leave(); } else if IsWindowVisible(self.pill) == 0 { ShowWindow(self.pill, SW_SHOWNOACTIVATE); }
            // Chữ chỉ đổi theo phút, nên mỗi phút mới thức dậy một lần.
            let wait = if self.job.is_some() { 1000 } else { (60 - t.rem_euclid(60)) as u32 * 1000 + 50 };
            SetTimer(self.pill, TICK, wait, None);
        }
    }

    fn enter(&mut self) {
        if self.hover { return; }
        self.hover = true;
        unsafe {
            TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.pill, dwHoverTime: 0 });
            SetTimer(self.pill, HOVER, 300, None);
        }
    }

    fn leave(&mut self) {
        self.hover = false;
        unsafe { KillTimer(self.pill, HOVER); ShowWindow(self.panel, SW_HIDE); }
    }

    fn open_panel(&self) {
        let Some(p) = self.draw_panel(now(), scale()) else { return };
        unsafe {
            let (mut r, mut info): (RECT, MONITORINFO) = (zeroed(), zeroed());
            GetWindowRect(self.pill, &mut r);
            info.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(self.pill, MONITOR_DEFAULTTONEAREST), &mut info);
            let (a, gap) = (info.rcWork, (6.0 * scale()) as i32);
            let x = (r.right - p.w).min(a.right - p.w - gap).max(a.left + gap);
            let y = if r.bottom + gap + p.h <= a.bottom { r.bottom + gap } else { r.top - gap - p.h };
            p.show(self.panel, x, y, 18.0 * scale());
            SetWindowPos(self.panel, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }

    fn drag(&mut self) {
        unsafe {
            KillTimer(self.pill, HOVER);
            ShowWindow(self.panel, SW_HIDE);
            let (mut before, mut r): (RECT, RECT) = (zeroed(), zeroed());
            GetWindowRect(self.pill, &mut before);
            ReleaseCapture();
            SendMessageW(self.pill, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
            GetWindowRect(self.pill, &mut r);
            if (r.left, r.top) == (before.left, before.top) { return; }
            let area = Self::work_area();
            self.settings.right = Some(area.right - r.right);
            self.settings.top = Some(r.top - area.top);
            self.save();
            self.hover = false;
        }
    }

    fn menu(&mut self) {
        unsafe {
            let m = CreatePopupMenu();
            let add = |id: usize, text: &str, on: bool| { AppendMenuW(m, MF_STRING | if on { MF_CHECKED } else { 0 }, id, to_wide(text).as_ptr()); };
            add(1, "Hiện thanh", !self.settings.hidden);
            add(2, "Mở cùng Windows", startup(None));
            add(3, "Đưa về góc phải trên", false);
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            add(5, "Tắt MU Match", false);
            let mut at = zeroed();
            GetCursorPos(&mut at);
            SetForegroundWindow(self.pill); // không có dòng này thì bấm ra ngoài menu không đóng
            let chosen = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, self.pill, null());
            PostMessageW(self.pill, WM_NULL, 0, 0);
            DestroyMenu(m);
            match chosen {
                1 => self.toggle(),
                2 => { startup(Some(!startup(None))); }
                3 => { self.settings.right = None; self.settings.top = None; self.save(); self.present(); }
                5 => { self.quitting = true; DestroyWindow(self.pill); }
                _ => {}
            }
        }
    }

    fn toggle(&mut self) {
        self.settings.hidden = !self.settings.hidden;
        self.save();
        self.tick();
    }
}

/// Đọc (None) hoặc đặt việc mở cùng Windows của người dùng này.
fn startup(set: Option<bool>) -> bool {
    let (key, name) = (w!(r"Software\Microsoft\Windows\CurrentVersion\Run"), w!("MU Match"));
    unsafe {
        match set {
            None => RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0,
            Some(true) => {
                let exe = to_wide(&format!("\"{}\"", std::env::current_exe().unwrap_or_default().display()));
                RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ, exe.as_ptr() as *const _, exe.len() as u32 * 2) == 0
            }
            Some(false) => RegDeleteKeyValueW(HKEY_CURRENT_USER, key, name) == 0,
        }
    }
}

/// Nền đỏ của Quỷ đỏ: mặt quỷ có sừng và cây đinh ba, tô chìm để chữ vẫn rõ.
fn red_devil(p: &Picture, w: f32, h: f32, x: f32, s: f32) {
    const FACE: &[[f32; 2]] = &[[4., 0.], [3., 16.], [9., 32.], [17., 41.], [15., 55.], [22., 73.], [36., 88.], [50., 100.], [64., 88.], [78., 73.], [85., 55.], [83., 41.], [91., 32.], [97., 16.], [96., 0.], [89., 14.], [74., 25.], [62., 26.], [50., 36.], [38., 26.], [26., 25.], [11., 14.]];
    const EYE_L: &[[f32; 2]] = &[[24., 46.], [44., 57.], [40., 62.], [30., 59.]];
    const EYE_R: &[[f32; 2]] = &[[76., 46.], [56., 57.], [60., 62.], [70., 59.]];
    const GRIN: &[[f32; 2]] = &[[30., 70.], [40., 75.], [50., 76.5], [60., 75.], [70., 70.], [61., 82.], [50., 86.], [39., 82.]];
    const FORK: &[[f32; 2]] = &[[47., 100.], [47., 42.], [28., 42.], [20., 34.], [20., 12.], [15., 14.], [23., 0.], [31., 14.], [26., 12.], [26., 32.], [31., 36.], [47., 36.], [47., 12.], [42., 14.], [50., -4.], [58., 14.], [53., 12.], [53., 36.], [69., 36.], [74., 32.], [74., 12.], [69., 14.], [77., 0.], [85., 14.], [80., 12.], [80., 34.], [72., 42.], [53., 42.], [53., 100.]];
    p.shade(R { x: 0.0, y: 0.0, w, h }, RED, DEEP);
    if h == w { return p.shape(&[FACE, EYE_L, EYE_R, GRIN], R { x: w * 0.19, y: w * 0.2, w: w * 0.62, h: w * 0.62 }, 0xFFFFFFFF); } // icon của app
    let size = (h * 1.35).min(190.0 * s);
    p.shape(&[FACE, EYE_L, EYE_R, GRIN], R { x: x - size / 2.0, y: h * 0.5 - size * 0.52, w: size, h: size }, SHADOW);
    // Bảng đủ cao thì cây đinh ba đứng trọn bên phải mặt quỷ; thanh thì thấp, chỉ thấy phần trên.
    let fork = if h > size * 1.2 {
        let (room, tall) = (w - x - size / 2.0, h - 28.0 * s);
        let wide = (room - 14.0 * s) / 0.65; // hình đinh ba rộng 65 phần trăm khung, bắt đầu từ 20
        R { x: x + size / 2.0 + 4.0 * s - wide * 0.2, y: 18.0 * s, w: wide, h: tall }
    } else {
        R { x: x + size * 0.5, y: h * 0.5 - size * 0.42, w: size, h: size }
    };
    p.shape(&[FORK], fork, SHADOW);
}

unsafe extern "system" fn on_message(window: HWND, message: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    unsafe {
        if APP.is_null() || window != app().pill { return DefWindowProcW(window, message, a, b); }
        match message {
            WM_TIMER if a == TICK => app().tick(),
            WM_TIMER if a == HOVER => { KillTimer(window, HOVER); app().open_panel(); }
            WM_MOUSEMOVE => app().enter(),
            WM_MOUSELEAVE => app().leave(),
            WM_LBUTTONDOWN => app().drag(),
            WM_WINDOWPOSCHANGING => (*(b as *mut WINDOWPOS)).hwndInsertAfter = HWND_BOTTOM, // luôn nằm sau mọi app
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            TRAY => match b as u32 {
                WM_LBUTTONUP => app().toggle(),
                WM_RBUTTONUP => app().menu(),
                _ => {}
            },
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => app().present(),
            WM_DESTROY => {
                let mut d: NOTIFYICONDATAW = zeroed();
                d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                d.hWnd = window;
                d.uID = 1;
                Shell_NotifyIconW(NIM_DELETE, &d);
                PostQuitMessage(0);
            }
            QUIT => { app().quitting = true; DestroyWindow(window); }
            m if m == app().taskbar_created => app().set_tray(NIM_ADD), // Explorer khởi động lại
            _ => return DefWindowProcW(window, message, a, b),
        }
        0
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE) };
    if args.get(1).is_some_and(|a| a == "--lay") {
        std::process::exit(fetch::run(&App::new().folder, now()));
    }
    if args.get(1).is_some_and(|a| a == "--tat") { return close_running(); }
    draw::start();
    if let [_, flag, size, file] = args.as_slice() && flag == "--icon" {
        let size: i32 = size.parse().unwrap_or(256);
        let p = Picture::new(size, size);
        red_devil(&p, size as f32, size as f32, 0.0, 1.0);
        return p.save(&PathBuf::from(file), size as f32 / 2.0);
    }
    let app_now = App::new();
    if let [_, flag, time, folder] = args.as_slice() && flag == "--anh" {
        // Vẽ ra tệp để soi: --anh <giây Unix> <thư mục>
        let (t, to) = (time.parse().unwrap_or(0), PathBuf::from(folder));
        let pill = app_now.draw_pill(t, 2.0);
        pill.save(&to.join("vien.png"), pill.h as f32 / 2.0);
        if let Some(p) = app_now.draw_panel(t, 1.5) { p.save(&to.join("bang.png"), 27.0); }
        return;
    }
    unsafe {
        CreateMutexW(null(), 0, w!("MuMatch-mot-ban"));
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        APP = Box::into_raw(Box::new(app_now));
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: instance, lpszClassName: w!("MuMatch"), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..zeroed() };
        RegisterClassW(&class);
        // Không vào taskbar và Alt+Tab, không cướp bàn phím của cửa sổ đang dùng.
        let window = |extra: u32, owner: HWND| CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | extra, w!("MuMatch"), w!("MU Match"), WS_POPUP, 0, 0, 1, 1, owner, null_mut(), instance, null());
        let a = app();
        a.panel = window(WS_EX_TRANSPARENT | WS_EX_TOPMOST, null_mut());
        a.taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        loop {
            // Thuộc về màn hình nền, để bấm Win+D vẫn còn thấy.
            a.pill = window(0, FindWindowW(w!("Progman"), null()));
            a.drawn.clear();
            a.set_tray(NIM_ADD);
            a.tick();
            let mut m = zeroed();
            while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { DispatchMessageW(&m); }
            if a.quitting { return; }
            // Explorer tắt thì Windows đóng theo thanh này: đợi màn hình nền trở lại rồi tạo lại.
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
    }
}

/// Bảo bản đang mở tự tắt và đợi nó tắt xong. Windows Installer gọi trước khi cập nhật hay gỡ.
fn close_running() {
    for _ in 0..30 {
        unsafe {
            let first = FindWindowExW(null_mut(), null_mut(), w!("MuMatch"), null());
            if first.is_null() { return; }
            let mut h = first;
            while !h.is_null() {
                PostMessageW(h, QUIT, 0, 0);
                h = FindWindowExW(null_mut(), h, w!("MuMatch"), null());
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}
