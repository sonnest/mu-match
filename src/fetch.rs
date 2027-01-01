//! Lấy lịch và logo từ ESPN rồi ghi ra tệp. Chạy trong một tiến trình riêng, xong là tắt,
//! nên bộ nhớ dùng để tải và đọc JSON không nằm lại trong thanh.
use crate::{live::{self, Live}, words::{Match, unix}};
use serde_json::Value;
use std::{ffi::c_void, fs, path::Path, ptr::null};
use windows_sys::Win32::Networking::WinHttp::*;

pub const TEAM: &str = "360";
/// Số trận hiện trong bảng.
pub const SHOWN: usize = 5;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn get(url: &str) -> Option<Vec<u8>> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    let open = |h: *mut c_void| if h.is_null() { None } else { Some(Handle(h)) };
    unsafe {
        let session = open(WinHttpOpen(wide(concat!("MuMatch/", env!("CARGO_PKG_VERSION"))).as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 15000, 15000, 15000, 20000);
        let connection = open(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let request = open(WinHttpOpenRequest(connection.0, wide("GET").as_ptr(), wide(&format!("/{path}")).as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE))?;
        let unpack = WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE;
        WinHttpSetOption(request.0, WINHTTP_OPTION_DECOMPRESSION, &unpack as *const u32 as *const c_void, 4);
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0 {
            return None;
        }
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), &mut status as *mut u32 as *mut c_void, &mut size, std::ptr::null_mut());
        if status != 200 {
            return None;
        }
        let (mut all, mut part, mut n) = (Vec::new(), vec![0u8; 32768], 0u32);
        loop {
            if WinHttpReadData(request.0, part.as_mut_ptr() as *mut c_void, part.len() as u32, &mut n) == 0 || all.len() > 20_000_000 {
                return None;
            }
            if n == 0 {
                return Some(all);
            }
            all.extend_from_slice(&part[..n as usize]);
        }
    }
}

fn save(path: &Path, bytes: &[u8]) -> Option<()> {
    let part = path.with_extension("tam");
    fs::write(&part, bytes).ok()?;
    fs::rename(&part, path).ok()
}

fn parse(json: &Value) -> Vec<(Match, String)> {
    let mut list: Vec<_> = json["events"].as_array().into_iter().flatten().filter_map(one).collect();
    list.sort_by_key(|(m, _)| m.at);
    list
}

/// Một trận thiếu dữ liệu thì bỏ qua, không làm mất các trận còn lại.
fn one(e: &Value) -> Option<(Match, String)> {
    let c = &e["competitions"][0];
    if matches!(c["status"]["type"]["name"].as_str(), Some("STATUS_POSTPONED" | "STATUS_CANCELED" | "STATUS_ABANDONED")) {
        return None;
    }
    let sides = c["competitors"].as_array()?;
    let us = sides.iter().find(|s| s["team"]["id"] == TEAM)?;
    let them = &sides.iter().find(|s| s["team"]["id"] != TEAM)?["team"];
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let logos = them["logos"].as_array();
    let logo = logos.and_then(|l| l.iter().find(|x| x["rel"].as_array().is_some_and(|r| r.iter().any(|t| t == "dark"))).or(l.first()));
    Some((
        Match {
            at: unix(e["date"].as_str()?)?,
            time_known: e["timeValid"].as_bool().unwrap_or(true),
            home: us["homeAway"] == "home",
            opponent_id: text(&them["id"]),
            opponent: them["shortDisplayName"].as_str().or(them["displayName"].as_str())?.to_string(),
            league: text(&e["league"]["name"]),
            event: text(&e["id"]),
        },
        logo.map(|l| text(&l["href"])).unwrap_or_default(),
    ))
}

pub fn safe_name(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect()
}

/// Logo bản 192 điểm cho nhẹ. `url` là địa chỉ ESPN ghi trong lịch.
fn logo(url: &str) -> Option<Vec<u8>> {
    get(&format!("https://a.espncdn.com/combiner/i?img={}&w=192&h=192", url.strip_prefix("https://a.espncdn.com")?))
}

/// 0: đủ; 2: có lịch nhưng thiếu logo; 1: không lấy được lịch.
pub fn run(folder: &Path, now: i64) -> i32 {
    let _ = fs::create_dir_all(folder.join("logo"));
    let Some(json) = get(&format!("https://site.api.espn.com/apis/site/v2/sports/soccer/all/teams/{TEAM}/schedule?fixture=true")).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return 1 };
    let found = parse(&json);
    if found.is_empty() {
        return 1;
    }
    let mut list: Vec<Match> = found.iter().map(|(m, _)| m.clone()).collect();
    // ESPN bỏ trận đang đá khỏi danh sách "sắp tới", nên giữ lại trận đó từ lịch cũ.
    let (_, old) = load(folder);
    list.extend(old.into_iter().filter(|m| m.at <= now && !m.over(now) && !found.iter().any(|(f, _)| (f.at - m.at).abs() < 12 * 3600)));
    list.sort_by_key(|m| m.at);
    list.retain(|m| !m.over(now));
    let lines: Vec<String> = [now.to_string()].into_iter().chain(list.iter().take(12).map(Match::to_line)).collect();
    if save(&folder.join("lich.txt"), lines.join("\n").as_bytes()).is_none() {
        return 1;
    }

    let mut complete = true;
    let mut want = |path: std::path::PathBuf, make: &dyn Fn() -> Option<Vec<u8>>| {
        if !path.exists() && make().and_then(|b| save(&path, &b)).is_none() {
            complete = false;
        }
    };
    let place = |id: &str| folder.join("logo").join(format!("{id}.png"));
    want(place(TEAM), &|| logo(&format!("https://a.espncdn.com/i/teamlogos/soccer/500-dark/{TEAM}.png")));
    for m in list.iter().take(SHOWN) {
        if let Some((id, _)) = m.league_logo() {
            want(place(&format!("giai-{id}-toi")), &|| logo(&format!("https://a.espncdn.com/i/leaguelogos/soccer/500-dark/{id}.png")));
        }
        if let Some((_, url)) = found.iter().find(|(f, _)| f == m) {
            want(place(&safe_name(&m.opponent_id)), &|| logo(url));
        }
    }
    let mut shirts = shirts(folder);
    let before = shirts.len();
    for m in list.iter().take(SHOWN) {
        if shirts.iter().all(|(id, ..)| *id != m.opponent_id) {
            match shirt_colors(&m.opponent_id) { Some((a, b)) => shirts.push((m.opponent_id.clone(), a, b)), None => complete = false }
        }
    }
    if shirts.len() > before {
        let lines: Vec<String> = shirts.iter().map(|(id, a, b)| format!("{id}\t{a:06x}\t{b:06x}")).collect();
        if save(&folder.join("mau-ao.txt"), lines.join("\n").as_bytes()).is_none() { complete = false; }
    }
    if complete { 0 } else { 2 }
}

/// Hỏi tỉ số trận đang đá. 0: có tỉ số; 3: bóng chưa lăn; 1: không hỏi được.
pub fn score(folder: &Path, now: i64) -> i32 {
    let ((_, matches), old) = (load(folder), load_live(folder));
    let Some(m) = live::to_watch(&matches, old.as_ref(), now).filter(|m| m.event.bytes().all(|b| b.is_ascii_digit())) else { return 1 };
    let Some(json) = get(&format!("https://site.api.espn.com/apis/site/v2/sports/soccer/all/scoreboard/{}", m.event)).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return 1 };
    match read_score(&json, m, now) {
        Some(Some(l)) => if save(&folder.join("tran.txt"), l.to_text().as_bytes()).is_some() { 0 } else { 1 },
        Some(None) => 3,
        None => 1,
    }
}

/// None: thiếu dữ liệu. Some(None): bóng chưa lăn, hoặc trận bị hoãn.
fn read_score(e: &Value, m: &Match, now: i64) -> Option<Option<Live>> {
    let c = &e["competitions"][0];
    let (kind, name) = (c["status"]["type"]["state"].as_str()?, c["status"]["type"]["name"].as_str()?);
    if kind == "pre" || matches!(name, "STATUS_POSTPONED" | "STATUS_CANCELED") { return Some(None); }
    let side = |which: &str| c["competitors"].as_array()?.iter().find(|s| s["homeAway"] == which);
    let number = |v: &Value| v.as_u64().map(|n| n as u32).or_else(|| v.as_str()?.parse().ok());
    let (home, away) = (side("home")?, side("away")?);
    let pens = number(&home["shootoutScore"]).zip(number(&away["shootoutScore"])).map(|(a, b)| [a, b]);
    Some(Some(Live {
        m: m.clone(),
        score: [number(&home["score"])?, number(&away["score"])?],
        status: live::status(name, c["status"]["displayClock"].as_str().unwrap_or(""), pens),
        seen: now,
        ended: if kind == "post" { now } else { 0 },
    }))
}

pub fn load_live(folder: &Path) -> Option<Live> { Live::from_text(&fs::read_to_string(folder.join("tran.txt")).ok()?) }

/// Màu chính và màu phụ của một đội. Đội không ghi màu thì tính là đen.
fn shirt_colors(id: &str) -> Option<(u32, u32)> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) { return Some((0, 0)); }
    let json: Value = serde_json::from_slice(&get(&format!("https://site.api.espn.com/apis/site/v2/sports/soccer/all/teams/{id}"))?).ok()?;
    let color = |name: &str| json["team"][name].as_str().and_then(|s| u32::from_str_radix(s, 16).ok()).unwrap_or(0) & 0xFFFFFF;
    Some((color("color"), color("alternateColor")))
}

/// Màu áo đã lưu: số của đội, màu chính, màu phụ.
pub fn shirts(folder: &Path) -> Vec<(String, u32, u32)> {
    let hex = |s: Option<&str>| u32::from_str_radix(s?, 16).ok();
    fs::read_to_string(folder.join("mau-ao.txt")).unwrap_or_default().lines().filter_map(|l| { let mut p = l.split('\t'); Some((p.next()?.to_string(), hex(p.next())?, hex(p.next())?)) }).collect()
}

/// Giờ lấy lịch và các trận đã lưu.
pub fn load(folder: &Path) -> (i64, Vec<Match>) {
    let text = fs::read_to_string(folder.join("lich.txt")).unwrap_or_default();
    let mut lines = text.lines();
    (lines.next().and_then(|l| l.parse().ok()).unwrap_or(0), lines.filter_map(Match::from_line).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Status;

    #[test]
    fn reads_the_feed_and_skips_what_is_broken() {
        let team = |id: &str, side: &str| serde_json::json!({"homeAway": side, "team": {"id": id, "shortDisplayName": id, "logos": [{"href": "a", "rel": ["full", "default"]}, {"href": "b", "rel": ["full", "dark"]}]}});
        let event = |date: &str, status: &str| serde_json::json!({"date": date, "timeValid": true, "league": {"name": "English FA Cup"}, "competitions": [{"status": {"type": {"name": status}}, "competitors": [team("360", "home"), team("7", "away")]}]});
        let all = parse(&serde_json::json!({"events": [event("2027-01-09T12:30Z", "STATUS_SCHEDULED"), event("2027-01-02T12:30Z", "STATUS_SCHEDULED"), event("2027-01-03T12:30Z", "STATUS_POSTPONED"), {"date": "x"}]}));
        assert_eq!(all.len(), 2);
        assert!(all[0].0.at < all[1].0.at);
        assert!(all[0].0.home && all[0].0.opponent == "7" && all[0].1 == "b");
    }

    #[test]
    fn reads_the_score() {
        let m = Match { at: 0, time_known: true, home: false, opponent_id: "7".into(), opponent: "7".into(), league: "FA Cup".into(), event: "1".into() };
        let feed = |state: &str, name: &str, clock: &str, pens: Option<[u32; 2]>| {
            let mut sides = [serde_json::json!({"homeAway": "away", "score": "2"}), serde_json::json!({"homeAway": "home", "score": "1"})];
            if let Some([a, b]) = pens { sides[1]["shootoutScore"] = a.into(); sides[0]["shootoutScore"] = b.into(); }
            serde_json::json!({"competitions": [{"status": {"displayClock": clock, "type": {"state": state, "name": name}}, "competitors": sides}]})
        };
        let read = |v: Value| read_score(&v, &m, 50).unwrap();
        assert_eq!(read(feed("pre", "STATUS_SCHEDULED", "0'", None)), None);
        assert_eq!(read(feed("post", "STATUS_POSTPONED", "0'", None)), None);
        let l = read(feed("in", "STATUS_FIRST_HALF", "30'", None)).unwrap();
        assert_eq!((l.score, l.status, l.seen, l.ended), ([1, 2], Status::Clock("30'".into()), 50, 0)); // đội nhà trước
        let l = read(feed("post", "STATUS_FINAL_PEN", "120'", Some([5, 4]))).unwrap();
        assert_eq!((l.status, l.ended), (Status::Penalties(5, 4), 50));
        assert_eq!(read_score(&serde_json::json!({}), &m, 50), None);
    }
}
