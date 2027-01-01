//! Trận đấu và mọi chữ hiện ra, bằng tiếng Việt hoặc tiếng Anh, luôn theo giờ Việt Nam.
//! Không đụng tới Windows, nên thử được bằng `cargo test`.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Lang { #[default] Vi, En }

/// Chữ cố định: dòng báo trên thanh và các mục của menu.
pub struct Words {
    pub fetching: &'static str,
    pub nothing: &'static str,
    pub soon: &'static str,
    pub show: &'static str,
    pub startup: &'static str,
    pub corner: &'static str,
    pub preview: &'static str,
    pub quit: &'static str,
}

const VI: Words = Words {
    fetching: "Đang lấy lịch MU",
    nothing: "MU chưa có lịch trận tới",
    soon: "sắp lăn bóng",
    show: "Hiện thanh",
    startup: "Mở cùng Windows",
    corner: "Đưa về góc phải trên",
    preview: "Xem thử lúc vào trận",
    quit: "Tắt MU Match",
};
const EN: Words = Words {
    fetching: "Getting MU fixtures",
    nothing: "No MU fixtures yet",
    soon: "about to kick off",
    show: "Show the pill",
    startup: "Start with Windows",
    corner: "Move to the top right",
    preview: "Preview a match",
    quit: "Quit MU Match",
};

impl Lang {
    pub fn words(self) -> &'static Words { match self { Lang::Vi => &VI, Lang::En => &EN } }

    fn date(self, day: i64, month: i64) -> String {
        let names = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        match self { Lang::Vi => format!("{day}/{month}"), Lang::En => format!("{day} {}", names[month as usize - 1]) }
    }

    /// Dòng cuối của bảng: giờ nào, lịch lấy từ đâu, lúc nào.
    pub fn source(self, fetched: i64) -> String {
        let (_, month, day, _, hour, minute) = vietnam(fetched);
        let date = self.date(day, month);
        match self {
            Lang::Vi => format!("Giờ Việt Nam, lịch lấy từ ESPN lúc {hour:02}:{minute:02} ngày {date}"),
            Lang::En => format!("Vietnam time, fixtures from ESPN at {hour:02}:{minute:02} on {date}"),
        }
    }
}

/// Dòng dưới tỉ số.
#[derive(Clone, Debug, PartialEq)]
pub enum Status { Clock(String), HalfTime, FullTime, ExtraTime, Penalties(u32, u32), Stopped, Lost }

impl Status {
    pub fn text(&self, lang: Lang) -> String {
        let (vi, en) = match self {
            Status::Clock(c) => return c.clone(),
            Status::Penalties(a, b) => return format!("{} {a} – {b}", if lang == Lang::Vi { "luân lưu" } else { "penalties" }),
            Status::HalfTime => ("nghỉ giữa hiệp", "half-time"),
            Status::FullTime => ("hết giờ", "full time"),
            Status::ExtraTime => ("hết hiệp phụ", "after extra time"),
            Status::Stopped => ("dừng trận", "match stopped"),
            Status::Lost => ("mất kết nối", "no connection"),
        };
        if lang == Lang::Vi { vi } else { en }.into()
    }

    /// Đọc lại từ tệp. Tệp luôn ghi chữ tiếng Việt, như bản 1.1, nên đổi ngôn ngữ hay cập nhật giữa trận vẫn đọc được.
    pub fn from_vi(text: &str) -> Status {
        use Status::*;
        if let Some((a, b)) = text.strip_prefix("luân lưu ").and_then(|t| t.split_once(" – ")) && let (Ok(a), Ok(b)) = (a.parse(), b.parse()) { return Penalties(a, b); }
        [HalfTime, FullTime, ExtraTime, Stopped].into_iter().find(|s| s.text(Lang::Vi) == text).unwrap_or_else(|| Clock(text.into()))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub at: i64, // giây Unix, giờ quốc tế
    pub time_known: bool,
    pub home: bool,
    pub opponent_id: String,
    pub opponent: String,
    pub league: String,
    pub event: String, // số của trận ở ESPN, để hỏi tỉ số
}

const MATCH_SECONDS: i64 = 130 * 60;

impl Match {
    pub fn over(&self, now: i64) -> bool {
        now >= self.at + MATCH_SECONDS
    }

    pub fn same(&self, other: &Match) -> bool {
        if self.event.is_empty() || other.event.is_empty() { self.at == other.at } else { self.event == other.event }
    }

    /// Đội nhà đứng trước: "MU - Brighton" là sân nhà, "Brighton - MU" là sân khách.
    pub fn title(&self) -> String {
        if self.home { format!("MU - {}", self.opponent) } else { format!("{} - MU", self.opponent) }
    }

    /// Số logo giải ở ESPN, và phần biểu tượng trong logo đó (trái, trên, rộng, cao; cả logo là 1).
    pub fn league_logo(&self) -> Option<(&'static str, [f32; 4])> {
        let all = [0.0, 0.0, 1.0, 1.0];
        Some(match self.league(Lang::En) {
            "Premier League" => ("23", [0.24, 0.0, 0.52, 0.66]),
            "FA Cup" => ("40", all),
            "League Cup" => ("41", all),
            "Champions League" => ("2", [0.22, 0.02, 0.56, 0.56]),
            "Europa League" => ("2310", all),
            "Conference League" | "Europa Conference League" => ("20296", all),
            _ => return None,
        })
    }

    pub fn league(&self, lang: Lang) -> &str {
        let s = self.league.as_str();
        let (vi, en) = match s {
            _ if s.ends_with("Premier League") => ("Ngoại hạng Anh", "Premier League"),
            _ if s.ends_with("FA Cup") => ("Cúp FA", "FA Cup"),
            _ if s.ends_with("League Cup") || s.ends_with("Carabao Cup") => ("Cúp Liên đoàn", "League Cup"),
            _ if s.contains("Friendly") => ("Giao hữu", "Friendly"),
            _ => return s.strip_prefix("UEFA ").unwrap_or(s),
        };
        if lang == Lang::Vi { vi } else { en }
    }

    pub fn when(&self, lang: Lang) -> String {
        let (_, month, day, weekday, hour, minute) = vietnam(self.at);
        let (names, unknown) = match lang {
            Lang::Vi => (["CN", "T2", "T3", "T4", "T5", "T6", "T7"], "chưa chốt giờ"),
            Lang::En => (["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"], "time TBC"),
        };
        let time = if self.time_known { format!("{hour:02}:{minute:02}") } else { unknown.into() };
        format!("{} {}, {time}", names[weekday], lang.date(day, month))
    }

    pub fn left(&self, now: i64, lang: Lang) -> String {
        let vi = lang == Lang::Vi;
        if now >= self.at {
            return match (self.time_known, vi) { (true, true) => "đang đá", (true, false) => "under way", (false, true) => "hôm nay", (false, false) => "today" }.into();
        }
        // Làm tròn lên từng phút, để "còn 1 phút" chỉ hết đúng lúc bóng lăn.
        let minutes = (self.at - now + 59) / 60;
        let (d, h, m) = (minutes / 1440, minutes % 1440 / 60, minutes % 60);
        let count = |n: i64, vi_name: &str, en_name: &str| if vi { format!(" {n} {vi_name}") } else { format!(" {n} {en_name}{}", if n == 1 { "" } else { "s" }) };
        let (days, hours, mins) = (|n| count(n, "ngày", "day"), |n| count(n, "giờ", "hour"), |n| count(n, "phút", "minute"));
        let rest = match (d, h, m) {
            (0, 0, m) => mins(m),
            (0, h, 0) => hours(h),
            (0, h, m) => hours(h) + &mins(m),
            (d, 0, _) => days(d),
            (d, h, _) => days(d) + &hours(h),
        };
        format!("{}{rest}", if vi { "còn" } else { "in" })
    }

    pub fn to_line(&self) -> String {
        let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        format!("{}\t{}\t{}\t{}\t{}\t{}\t{}", self.at, self.time_known as u8, self.home as u8, clean(&self.opponent_id), clean(&self.opponent), clean(&self.league), clean(&self.event))
    }

    pub fn from_line(line: &str) -> Option<Match> {
        let p: Vec<&str> = line.split('\t').collect();
        if p.len() < 6 {
            return None;
        }
        Some(Match { at: p[0].parse().ok()?, time_known: p[1] == "1", home: p[2] == "1", opponent_id: p[3].into(), opponent: p[4].into(), league: p[5].into(), event: p.get(6).copied().unwrap_or_default().into() })
    }
}

/// Màu áo MU ở kiểu hai màu.
pub const MU_SHIRT: u32 = 0xB3141B;

/// Màu nền cho nửa của đối thủ, chọn từ màu chính và màu phụ: khác đỏ của MU, không lẫn vào phần giữa màu tối, chữ trắng đọc được.
pub fn shirt(main: u32, other: u32) -> u32 {
    let parts = |c: u32| [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32];
    let light = |c: u32| { let [r, g, b] = parts(c); r * 0.299 + g * 0.587 + b * 0.114 };
    let like_mu = |c: u32| parts(c).iter().zip(parts(MU_SHIRT)).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt() < 80.0;
    let chosen = if like_mu(main) { other } else { main };
    let chosen = if like_mu(chosen) { 0x33363C } else { chosen };
    // Dịu bớt màu quá gắt như đỏ của MU đã dịu, và xanh dương thuần thì thêm chút lục cho khỏi ngả tím.
    let [r, g, b] = parts(chosen);
    let k = (184.0 / r.max(g).max(b).max(1.0)).min(1.0);
    let (r, g, b) = (r * k, g * k, b * k);
    let g = if b > r * 2.0 { g.max(b * 0.35) } else { g };
    let chosen = (r.round() as u32) << 16 | (g.round() as u32) << 8 | b.round() as u32;
    let (now, [r, g, b]) = (light(chosen), parts(chosen));
    let pack = |r: f32, g: f32, b: f32| (r.round() as u32) << 16 | (g.round() as u32) << 8 | b.round() as u32;
    if now > 120.0 { let k = 120.0 / now; pack(r * k, g * k, b * k) } else if now < 48.0 && r.max(g).max(b) < 110.0 { let up = 48.0 - now; pack(r + up, g + up, b + up) } else { chosen }
}

/// (năm, tháng, ngày, thứ tính từ chủ nhật, giờ, phút) ở GMT+7.
pub fn vietnam(unix: i64) -> (i64, i64, i64, usize, i64, i64) {
    let t = unix + 7 * 3600;
    let (days, sec) = (t.div_euclid(86400), t.rem_euclid(86400));
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (month <= 2) as i64, month, doy - (153 * mp + 2) / 5 + 1, (days + 4).rem_euclid(7) as usize, sec / 3600, sec % 3600 / 60)
}

/// "2027-01-02T12:30Z" thành giây Unix.
pub fn unix(text: &str) -> Option<i64> {
    let n = |a: usize, b: usize| text.get(a..b)?.parse::<i64>().ok();
    let (y, m, d, h, min) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?);
    if !text.ends_with('Z') || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = y - (m <= 2) as i64;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146097 + doe - 719468) * 86400 + h * 3600 + min * 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Match {
        Match { at: unix(text).unwrap(), time_known: true, home: false, opponent_id: "331".into(), opponent: "Brighton".into(), league: "English Premier League".into(), event: "401878728".into() }
    }

    #[test]
    fn vietnam_time() {
        for (time, vi, en) in [
            ("2027-01-02T12:30Z", "T7 2/1, 19:30", "Sat 2 Jan, 19:30"),
            ("2027-01-07T20:00Z", "T6 8/1, 03:00", "Fri 8 Jan, 03:00"),
            ("2028-02-28T17:00Z", "T3 29/2, 00:00", "Tue 29 Feb, 00:00"),
            ("2026-12-31T16:59Z", "T5 31/12, 23:59", "Thu 31 Dec, 23:59"),
            ("2027-05-23T15:00Z", "CN 23/5, 22:00", "Sun 23 May, 22:00"),
        ] {
            assert_eq!((at(time).when(Lang::Vi).as_str(), at(time).when(Lang::En).as_str()), (vi, en));
        }
        let m = Match { time_known: false, ..at("2027-01-02T12:30Z") };
        assert_eq!((m.when(Lang::Vi), m.when(Lang::En)), ("T7 2/1, chưa chốt giờ".into(), "Sat 2 Jan, time TBC".into()));
        assert_eq!((m.left(m.at, Lang::Vi), m.left(m.at, Lang::En)), ("hôm nay".into(), "today".into()));
        assert_eq!(Lang::Vi.source(m.at), "Giờ Việt Nam, lịch lấy từ ESPN lúc 19:30 ngày 2/1");
        assert_eq!(Lang::En.source(m.at), "Vietnam time, fixtures from ESPN at 19:30 on 2 Jan");
        assert_eq!(unix("1970-01-01T00:00Z"), Some(0));
        assert_eq!(unix("x"), None);
    }

    #[test]
    fn countdown() {
        let m = at("2027-01-02T12:30Z");
        for (seconds, vi, en) in [
            (5 * 86400 + 3 * 3600, "còn 5 ngày 3 giờ", "in 5 days 3 hours"),
            (86400 + 3600, "còn 1 ngày 1 giờ", "in 1 day 1 hour"),
            (2 * 86400, "còn 2 ngày", "in 2 days"),
            (86400, "còn 1 ngày", "in 1 day"),
            (86400 - 60, "còn 23 giờ 59 phút", "in 23 hours 59 minutes"),
            (7200, "còn 2 giờ", "in 2 hours"),
            (3660, "còn 1 giờ 1 phút", "in 1 hour 1 minute"),
            (45 * 60, "còn 45 phút", "in 45 minutes"),
            (5, "còn 1 phút", "in 1 minute"),
            (0, "đang đá", "under way"),
        ] {
            assert_eq!((m.left(m.at - seconds, Lang::Vi).as_str(), m.left(m.at - seconds, Lang::En).as_str()), (vi, en));
        }
        assert!(!m.over(m.at + 129 * 60) && m.over(m.at + 130 * 60));
    }

    #[test]
    fn status_in_both_languages_and_back_from_the_file() {
        use Status::*;
        for (status, vi, en) in [
            (Clock("45+2'".into()), "45+2'", "45+2'"),
            (HalfTime, "nghỉ giữa hiệp", "half-time"),
            (FullTime, "hết giờ", "full time"),
            (ExtraTime, "hết hiệp phụ", "after extra time"),
            (Penalties(4, 3), "luân lưu 4 – 3", "penalties 4 – 3"),
            (Stopped, "dừng trận", "match stopped"),
        ] {
            assert_eq!((status.text(Lang::Vi).as_str(), status.text(Lang::En).as_str()), (vi, en));
            assert_eq!(Status::from_vi(vi), status);
        }
        assert_eq!((Lost.text(Lang::Vi), Lost.text(Lang::En)), ("mất kết nối".into(), "no connection".into()));
    }

    #[test]
    fn english_has_no_vietnamese_left() {
        let w = Lang::En.words();
        let mut all: Vec<String> = [w.fetching, w.nothing, w.soon, w.show, w.startup, w.corner, w.preview, w.quit].map(String::from).into();
        for league in ["English Premier League", "English FA Cup", "English Carabao Cup", "Club Friendly", "UEFA Europa League"] { all.push(Match { league: league.into(), ..at("2027-01-02T12:30Z") }.league(Lang::En).into()); }
        assert!(all.iter().all(|t| !t.is_empty() && t.is_ascii()), "{all:?}");
    }

    #[test]
    fn shirts() {
        assert_eq!(shirt(0x144992, 0xFFFFFF), 0x144992); // Chelsea giữ màu xanh
        assert_eq!(shirt(0x0606FA, 0x005F60), 0x0440B8); // Brighton dịu lại
        assert_eq!(shirt(0xE20520, 0x003399), 0x003699); // Arsenal trùng đỏ thì lấy màu phụ
        assert_eq!(shirt(0xDA020E, 0xDA020E), 0x33363C); // cả hai đều đỏ
        assert_eq!(shirt(0x000000, 0x0B1B3D), 0x303030); // Newcastle đen được nâng lên
        let white = shirt(0xFFFFFF, 0x000000);
        assert!(white >> 16 == 120 && white & 255 == 120); // áo trắng hạ thành xám
    }

    #[test]
    fn leagues_and_lines() {
        let m = at("2027-01-02T12:30Z");
        for (league, vi, en) in [
            ("English Premier League", "Ngoại hạng Anh", "Premier League"),
            ("English FA Cup", "Cúp FA", "FA Cup"),
            ("English Carabao Cup", "Cúp Liên đoàn", "League Cup"),
            ("Club Friendly", "Giao hữu", "Friendly"),
            ("UEFA Champions League", "Champions League", "Champions League"),
        ] {
            let m = Match { league: league.into(), ..m.clone() };
            assert_eq!((m.league(Lang::Vi), m.league(Lang::En)), (vi, en));
        }
        assert_eq!(m.league_logo().unwrap().0, "23");
        assert_eq!(m.title(), "Brighton - MU");
        assert_eq!(Match { home: true, ..m.clone() }.title(), "MU - Brighton");
        assert_eq!(Match::from_line(&m.to_line()), Some(m));
        assert_eq!(Match::from_line("hỏng"), None);
    }
}
