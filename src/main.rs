//! MU Match: viên thuốc nhỏ ở góc phải trên màn hình nền, nằm sau mọi app, báo trận Manchester United sắp tới,
//! và tỉ số khi trận đang đá.
//! Lịch và logo lấy từ dữ liệu công khai của ESPN. Không tài khoản, không tốn tiền, không dùng AI.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod draw;
mod fetch;
mod live;
mod pill;
mod words;

use draw::{Picture, R};
use live::Live;
use pill::{Frame, Move, Scene};
use std::{fs, mem::zeroed, path::PathBuf, process::{Child, Command}, ptr::{null, null_mut}, time::{Instant, SystemTime, UNIX_EPOCH}};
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
const MOTION: usize = 3;
const TRAY: u32 = WM_APP + 1;
const QUIT: u32 = WM_APP + 2;
const TRIAL: u32 = WM_APP + 3;
const MARGIN: f32 = 16.0;

const WHITE: u32 = 0xFFF4F5F7;
const SOFT: u32 = 0xFFF3D3D0;
const RED: u32 = 0xFFC8171E;
const DEEP: u32 = 0xFF5E060B;
const SHADOW: u32 = 0x59200003;

#[derive(Default)]
struct Settings { right: Option<i32>, top: Option<i32>, hidden: bool }

/// Một chuyển động đang chạy, từ cảnh cũ sang cảnh mới.
struct Motion { way: Move, began: Instant, from: Scene, to: Scene }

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
    asking: bool, // việc đang chạy là hỏi tỉ số, không phải lấy lịch
    next_fetch: i64,
    next_score: i64,
    late: bool, // tới giờ mà ESPN báo bóng chưa lăn
    live: Option<Live>,
    shown: Option<Live>, // trận có tỉ số đang hiện trên thanh
    motion: Option<Motion>,
    trial: Option<Instant>, // đang chiếu thử một trận
    dragging: bool,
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
        let live = fetch::load_live(&folder);
        App { folder, settings, live, asking: false, next_score: 0, late: false, shown: None, motion: None, trial: None, dragging: false, fetched, matches, pill: null_mut(), panel: null_mut(), tray: null_mut(), tray_is_logo: false, picture: None, drawn: String::new(), version: 0, job: None, next_fetch: 0, hover: false, quitting: false, taskbar_created: 0 }
    }

    fn save(&self) {
        let s = &self.settings;
        let mut text = format!("an={}\n", s.hidden as u8);
        if let (Some(r), Some(t)) = (s.right, s.top) { text += &format!("phai={r}\ntren={t}\n"); }
        let _ = fs::write(self.folder.join("cai-dat.txt"), text);
    }

    fn next(&self, now: i64) -> Option<&Match> { live::next(&self.matches, self.live.as_ref(), now) }
    fn logo(&self, id: &str) -> Option<Picture> { Picture::open(&self.folder.join("logo").join(format!("{}.png", fetch::safe_name(id)))) }

    fn left(&self, m: &Match, now: i64) -> String {
        if self.late && now >= m.at { "sắp lăn bóng".into() } else { m.left(now) }
    }

    /// Trận có tỉ số phải hiện lúc này, kể cả trận chiếu thử: vào trận, MU ghi bàn, hết giờ.
    fn on_now(&self, now: i64) -> Option<Live> {
        let Some(began) = self.trial else { return self.live.clone().filter(|l| l.shown(now)) };
        let (t, m) = (began.elapsed().as_secs_f32(), self.next(now)?.clone());
        let goal = (t >= 6.0) as u32;
        let score = if m.home { [goal, 0] } else { [0, goal] };
        let status = if t < 6.0 { "1'" } else if t < 9.5 { "23'" } else { "hết giờ" };
        Some(Live { m, score, status: status.into(), seen: now, ended: 0 })
    }

    fn scene(&self, live: Option<&Live>, now: i64) -> Scene {
        let Some(m) = live.map(|l| &l.m).or(self.next(now)) else {
            return Scene { notice: if self.fetched == 0 { "Đang lấy lịch MU" } else { "MU chưa có lịch trận tới" }.into(), ..Scene::default() };
        };
        let saved = fetch::shirts(&self.folder);
        let (main, other) = saved.iter().find(|(id, ..)| *id == m.opponent_id).map_or((0, 0), |(_, a, b)| (*a, *b));
        let (us, them) = (("MU".to_string(), words::MU_SHIRT), (m.opponent.clone(), words::shirt(main, other)));
        let [a, b] = if m.home { [us, them] } else { [them, us] };
        Scene {
            notice: String::new(),
            names: [a.0, b.0],
            ours: if m.home { 0 } else { 1 },
            crests: self.crests(m),
            info: [self.left(m, now), format!("{}, {}", m.league_vi(), m.when())],
            score: live.map(|l| format!("{} – {}", l.score[0], l.score[1])).unwrap_or_default(),
            status: live.map(|l| l.status(now).to_string()).unwrap_or_default(),
            shirts: [a.1, b.1],
        }
    }

    /// Logo giải, bản cho nền tối: hình và tỉ lệ rộng trên cao.
    fn league_mark(&self, m: &Match) -> Option<(Picture, [f32; 4], f32)> {
        let (id, part) = m.league_logo()?;
        let logo = self.logo(&format!("giai-{id}-toi"))?;
        let ratio = part[2] * logo.w as f32 / (part[3] * logo.h as f32);
        Some((logo, part, ratio))
    }

    /// Logo hai đội, đội nhà trước.
    fn crests(&self, m: &Match) -> [Option<Picture>; 2] {
        let (us, them) = (self.logo(fetch::TEAM), self.logo(&m.opponent_id));
        if m.home { [us, them] } else { [them, us] }
    }

    /// Bảng hiện ra khi rê chuột vào: năm trận tới, đủ hai đội, giải, ngày giờ, còn bao lâu.
    fn draw_panel(&self, now: i64, s: f32) -> Option<Picture> {
        // Trận đang đá đứng đầu, kể cả khi hiệp phụ kéo dài quá giờ dự kiến; trận đã xong thì thôi.
        let live = self.live.as_ref().filter(|l| l.shown(now));
        let rest = self.matches.iter().filter(|m| !m.over(now) && !self.live.as_ref().is_some_and(|l| l.m.same(m)));
        let list: Vec<&Match> = live.map(|l| &l.m).into_iter().chain(rest).take(fetch::SHOWN).collect();
        if list.is_empty() { return None; }
        let (width, pad, row, crest) = (380.0 * s, 18.0 * s, 48.0 * s, 18.0 * s);
        let p = Picture::new(width as i32, (pad * 0.5 + row * list.len() as f32 + 32.0 * s) as i32);
        red_devil(&p, width, p.h as f32, width * 0.5, s);
        for (i, m) in list.iter().enumerate() {
            let y = pad * 0.5 + row * i as f32;
            if i > 0 { p.fill(R { x: pad, y, w: width - pad * 2.0, h: 1.0 }, 0x26FFFFFF); }
            let title = m.title();
            let wide = p.measure(&title, 13.0 * s, true).min(165.0 * s);
            let crests = self.crests(m);
            let mut x = pad;
            if let Some(c) = &crests[0] { p.contain(c, R { x, y: y + 6.0 * s, w: crest, h: crest }); x += crest + 5.0 * s; }
            p.text(&title, 13.0 * s, true, WHITE, R { x, y: y + 5.0 * s, w: wide + 1.0, h: 20.0 * s }, false);
            if let Some(c) = &crests[1] { p.contain(c, R { x: x + wide + 5.0 * s, y: y + 6.0 * s, w: crest, h: crest }); }
            // Logo giải nằm giữa cột của huy hiệu, nên tên giải thẳng hàng với tên đội.
            if let Some((logo, part, _)) = self.league_mark(m) { p.contain_part(&logo, part, R { x: pad, y: y + 26.0 * s, w: crest, h: 15.0 * s }); }
            p.text(m.league_vi(), 11.0 * s, false, SOFT, R { x: pad + crest + 5.0 * s, y: y + 25.0 * s, w: 180.0 * s, h: 17.0 * s }, false);
            let end = R { x: width - pad - 130.0 * s, y: y + 5.0 * s, w: 130.0 * s, h: 20.0 * s };
            let (top, under) = match live { Some(l) if i == 0 => (format!("{} – {}", l.score[0], l.score[1]), l.status(now).to_string()), _ => (m.when(), self.left(m, now)) };
            p.text(&top, 13.0 * s, true, WHITE, end, true);
            p.text(&under, 11.0 * s, false, SOFT, R { y: y + 25.0 * s, h: 17.0 * s, ..end }, true);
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
        if self.motion.is_some() { return; } // xong chuyển động sẽ tự vẽ lại
        if self.trial.is_some_and(|began| began.elapsed().as_secs_f32() > 13.0) { self.trial = None; }
        let (t, s) = (now(), scale());
        let on = self.on_now(t);
        let way = match (&self.shown, &on) {
            (None, Some(_)) => Some(Move::Enter),
            (Some(_), None) => Some(Move::Leave),
            (Some(a), Some(b)) if a.m.same(&b.m) => (0..2).find(|&i| b.score[i] > a.score[i]).map(Move::Goal),
            _ => None,
        };
        let to = self.scene(on.as_ref(), t);
        let before = std::mem::replace(&mut self.shown, on);
        if let Some(way) = way && self.picture.is_some() && !self.settings.hidden && motion_allowed() {
            self.motion = Some(Motion { way, began: Instant::now(), from: self.scene(before.as_ref(), t), to });
            unsafe { SetTimer(self.pill, MOTION, 10, None) };
            return;
        }
        let key = format!("{:?}{:?}{}{}{}{}{}", to.names, to.info, to.score, to.status, to.notice, self.version, s);
        if key == self.drawn { return; }
        self.picture = Some(to.draw(if self.shown.is_some() { &Frame::PLAYING } else { &Frame::BEFORE }, None, s));
        self.drawn = key;
        self.present();
        self.set_tray(NIM_MODIFY);
    }

    /// Một khung hình của chuyển động.
    fn step(&mut self) {
        let Some(m) = &self.motion else { return };
        let t = m.began.elapsed().as_secs_f32();
        if t >= m.way.length() {
            unsafe { KillTimer(self.pill, MOTION) };
            self.motion = None;
            self.drawn.clear();
            return self.refresh();
        }
        self.picture = Some(m.draw(t, scale()));
        if !self.dragging { self.present(); }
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
        let t = now();
        let line = match (self.live.as_ref().filter(|l| l.shown(t)), self.next(t)) {
            (Some(l), _) => { let [a, b] = if l.m.home { ["MU", &l.m.opponent] } else { [&l.m.opponent, "MU"] }; format!("{a} {} – {} {b}\n{}", l.score[0], l.score[1], l.status(t)) }
            (_, Some(m)) => format!("{}\n{}, {}", m.title(), m.when(), self.left(m, t)),
            _ => "MU Match".into(),
        };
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

    /// Hỏi mạng trong một tiến trình riêng.
    fn work(&mut self, what: &str) {
        self.job = std::env::current_exe().ok().and_then(|exe| Command::new(exe).arg(what).spawn().ok());
        self.asking = what == "--ti-so";
    }

    fn fetch(&mut self) {
        if self.job.is_some() { return; }
        self.work("--lay");
        self.next_fetch = now() + 300;
        unsafe { SetTimer(self.pill, TICK, 1000, None) };
    }

    fn tick(&mut self) {
        let t = now();
        if let Some(job) = &mut self.job {
            if let Ok(Some(status)) = job.try_wait() {
                self.job = None;
                if self.asking {
                    self.late = status.code() == Some(3);
                    self.live = fetch::load_live(&self.folder);
                } else if let Some(code @ (0 | 2)) = status.code() {
                    (self.fetched, self.matches) = fetch::load(&self.folder);
                    self.version += 1;
                    let soon = self.next(t).is_some_and(|m| m.at - t < 86400);
                    self.next_fetch = t + if soon || code == 2 { 1800 } else { 3 * 3600 };
                }
            }
        } else if live::to_watch(&self.matches, self.live.as_ref(), t).is_some() && (t >= self.next_score || self.next_score > t + 60) {
            self.next_score = t + 30;
            self.work("--ti-so");
        } else if t >= self.next_fetch || self.next_fetch > t + 4 * 3600 {
            self.fetch();
        }
        self.refresh();
        unsafe {
            if self.settings.hidden { ShowWindow(self.pill, SW_HIDE); self.leave(); } else if IsWindowVisible(self.pill) == 0 { ShowWindow(self.pill, SW_SHOWNOACTIVATE); }
            // Chữ chỉ đổi theo phút, nên mỗi phút mới thức dậy một lần; đang đá thì thêm lúc hỏi tỉ số.
            let minute = (60 - t.rem_euclid(60)) as u32 * 1000 + 50;
            let watching = live::to_watch(&self.matches, self.live.as_ref(), t).is_some();
            let wait = if self.job.is_some() { 500 } else if self.trial.is_some() { 250 } else if watching { minute.min((self.next_score - t).clamp(1, 30) as u32 * 1000) } else { minute };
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
            self.dragging = true;
            SendMessageW(self.pill, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
            self.dragging = false;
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
            if self.shown.is_none() && self.next(now()).is_some() { add(4, "Xem thử lúc vào trận", false); }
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
                4 => self.try_out(),
                5 => { self.quitting = true; DestroyWindow(self.pill); }
                _ => {}
            }
        }
    }

    /// Chiếu thử 13 giây: vào trận, MU ghi bàn, hết giờ. Không đụng tới trận đang đá thật.
    fn try_out(&mut self) {
        if self.shown.is_some() || self.motion.is_some() || self.next(now()).is_none() { return; }
        self.settings.hidden = false;
        self.trial = Some(Instant::now());
        self.tick();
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

/// Người dùng tắt hiệu ứng trong Windows thì đổi thẳng, không chuyển động.
fn motion_allowed() -> bool {
    let mut on = 1i32;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as *mut _, 0) };
    on != 0
}

impl Motion {
    fn draw(&self, t: f32, s: f32) -> Picture {
        let (frame, new) = self.way.at(t);
        // Sang trận khác thì bề rộng khác: đi dần tới đó trong lúc hai đội khép lại.
        let width = (self.way == Move::Leave).then(|| {
            let k = ((t - 0.55) / 0.75).clamp(0.0, 1.0);
            self.from.width(&Frame::PLAYING) + (self.to.width(&Frame::BEFORE) - self.from.width(&Frame::PLAYING)) * k * k * (3.0 - 2.0 * k)
        });
        if new { &self.to } else { &self.from }.draw(&frame, width, s)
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
            WM_TIMER if a == MOTION => app().step(),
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
            TRIAL => app().try_out(),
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
    if args.get(1).is_some_and(|a| a == "--ti-so") {
        std::process::exit(fetch::score(&App::new().folder, now()));
    }
    if args.get(1).is_some_and(|a| a == "--tat") { return close_running(); }
    if args.get(1).is_some_and(|a| a == "--thu") {
        tell(TRIAL);
        return;
    }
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
        let round = |p: Picture, name: &str| p.save(&to.join(name), p.h as f32 / 2.0);
        let on = app_now.on_now(t);
        round(app_now.scene(on.as_ref(), t).draw(if on.is_some() { &Frame::PLAYING } else { &Frame::BEFORE }, None, 2.0), "vien.png");
        // Từng khung hình lúc vào trận, MU ghi bàn và hết trận, 30 hình một giây.
        if let Some(m) = app_now.next(t).cloned() {
            let live = |a: u32, status: &str| Live { score: if m.home { [a, 0] } else { [0, a] }, m: m.clone(), status: status.into(), seen: t, ended: 0 };
            let (one, two) = (live(0, "1'"), live(1, "23'"));
            let moves = [("vao", Move::Enter, None, Some(&one)), ("ban", Move::Goal(1 - m.home as usize), Some(&one), Some(&two)), ("het", Move::Leave, Some(&two), None)];
            for (name, way, a, b) in moves {
                let motion = Motion { way, began: Instant::now(), from: app_now.scene(a, t), to: app_now.scene(b, t) };
                for i in 0..=(way.length() * 30.0) as u32 { round(motion.draw(i as f32 / 30.0, 2.0), &format!("{name}-{i:03}.png")); }
            }
        }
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

/// Gửi cho mọi cửa sổ của bản đang mở; chỉ thanh mới làm theo. false: không có bản nào đang mở.
fn tell(message: u32) -> bool {
    let (mut h, mut any) = (null_mut(), false);
    loop {
        unsafe {
            h = FindWindowExW(null_mut(), h, w!("MuMatch"), null());
            if h.is_null() { return any; }
            any = true;
            PostMessageW(h, message, 0, 0);
        }
    }
}

/// Bảo bản đang mở tự tắt và đợi nó tắt xong. Windows Installer gọi trước khi cập nhật hay gỡ.
fn close_running() {
    for _ in 0..30 {
        if !tell(QUIT) { return; }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}
