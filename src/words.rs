//! Trận đấu và chữ hiện ra, giờ Việt Nam. Không đụng tới Windows, nên thử được bằng `cargo test`.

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
        Some(match self.league_vi() {
            "Ngoại hạng Anh" => ("23", [0.24, 0.0, 0.52, 0.66]),
            "Cúp FA" => ("40", all),
            "Cúp Liên đoàn" => ("41", all),
            "Champions League" => ("2", [0.22, 0.02, 0.56, 0.56]),
            "Europa League" => ("2310", all),
            "Conference League" | "Europa Conference League" => ("20296", all),
            _ => return None,
        })
    }

    pub fn league_vi(&self) -> &str {
        let s = self.league.as_str();
        match s {
            _ if s.ends_with("Premier League") => "Ngoại hạng Anh",
            _ if s.ends_with("FA Cup") => "Cúp FA",
            _ if s.ends_with("League Cup") || s.ends_with("Carabao Cup") => "Cúp Liên đoàn",
            _ if s.contains("Friendly") => "Giao hữu",
            _ => s.strip_prefix("UEFA ").unwrap_or(s),
        }
    }

    pub fn when(&self) -> String {
        let (_, month, day, weekday, hour, minute) = vietnam(self.at);
        let name = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"][weekday];
        if self.time_known { format!("{name} {day}/{month}, {hour:02}:{minute:02}") } else { format!("{name} {day}/{month}, chưa chốt giờ") }
    }

    pub fn left(&self, now: i64) -> String {
        if now >= self.at {
            return if self.time_known { "đang đá" } else { "hôm nay" }.into();
        }
        // Làm tròn lên từng phút, để "còn 1 phút" chỉ hết đúng lúc bóng lăn.
        let minutes = (self.at - now + 59) / 60;
        let (d, h, m) = (minutes / 1440, minutes % 1440 / 60, minutes % 60);
        match (d, h, m) {
            (0, 0, m) => format!("còn {m} phút"),
            (0, h, 0) => format!("còn {h} giờ"),
            (0, h, m) => format!("còn {h} giờ {m} phút"),
            (d, 0, _) => format!("còn {d} ngày"),
            (d, h, _) => format!("còn {d} ngày {h} giờ"),
        }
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
        assert_eq!(at("2027-01-02T12:30Z").when(), "T7 2/1, 19:30");
        assert_eq!(at("2027-01-07T20:00Z").when(), "T6 8/1, 03:00");
        assert_eq!(at("2028-02-28T17:00Z").when(), "T3 29/2, 00:00");
        assert_eq!(at("2026-12-31T17:00Z").when(), "T6 1/1, 00:00");
        assert_eq!(Match { time_known: false, ..at("2027-01-02T12:30Z") }.when(), "T7 2/1, chưa chốt giờ");
        assert_eq!(unix("1970-01-01T00:00Z"), Some(0));
        assert_eq!(unix("x"), None);
    }

    #[test]
    fn countdown() {
        let m = at("2027-01-02T12:30Z");
        let left = |seconds: i64| m.left(m.at - seconds);
        assert_eq!(left(5 * 86400 + 3 * 3600), "còn 5 ngày 3 giờ");
        assert_eq!(left(2 * 86400), "còn 2 ngày");
        assert_eq!(left(86400), "còn 1 ngày");
        assert_eq!(left(86400 - 60), "còn 23 giờ 59 phút");
        assert_eq!(left(7200), "còn 2 giờ");
        assert_eq!(left(45 * 60), "còn 45 phút");
        assert_eq!(left(5), "còn 1 phút");
        assert_eq!(left(0), "đang đá");
        assert!(!m.over(m.at + 129 * 60) && m.over(m.at + 130 * 60));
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
        assert_eq!(m.league_vi(), "Ngoại hạng Anh");
        assert_eq!(m.title(), "Brighton - MU");
        assert_eq!(Match { home: true, ..m.clone() }.title(), "MU - Brighton");
        assert_eq!(Match { league: "UEFA Champions League".into(), ..m.clone() }.league_vi(), "Champions League");
        assert_eq!(Match::from_line(&m.to_line()), Some(m));
        assert_eq!(Match::from_line("hỏng"), None);
    }
}
