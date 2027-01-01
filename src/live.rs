//! Trận đang đá và vừa đá xong: lúc nào theo dõi, lúc nào hiện tỉ số. Không đụng tới Windows.
use crate::words::{Lang, Match, Status};

const LONGEST: i64 = 4 * 3600; // kể cả hiệp phụ, luân lưu và đá muộn
const KEEP: i64 = 30 * 60; // giữ kết quả sau khi hết trận
const LOST: i64 = 5 * 60; // quá lâu không hỏi được tỉ số

#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    pub m: Match,
    pub score: [u32; 2], // đội nhà trước
    pub status: Status,
    pub seen: i64,
    pub ended: i64, // 0 là còn đá
}

impl Live {
    pub fn shown(&self, now: i64) -> bool {
        if self.ended == 0 { now < self.m.at + LONGEST } else { now < self.ended + KEEP }
    }

    pub fn status(&self, now: i64) -> &Status {
        if self.ended == 0 && now - self.seen > LOST { &Status::Lost } else { &self.status }
    }

    pub fn to_text(&self) -> String {
        format!("{}\n{} {}\n{}\n{} {}", self.m.to_line(), self.score[0], self.score[1], self.status.text(Lang::Vi), self.seen, self.ended)
    }

    pub fn from_text(text: &str) -> Option<Live> {
        let mut l = text.lines();
        let m = Match::from_line(l.next()?)?;
        let (a, b) = l.next()?.split_once(' ')?;
        let status = Status::from_vi(l.next()?);
        let (seen, ended) = l.next()?.split_once(' ')?;
        Some(Live { m, score: [a.parse().ok()?, b.parse().ok()?], status, seen: seen.parse().ok()?, ended: ended.parse().ok()? })
    }
}

/// Trận cần hỏi tỉ số lúc này.
pub fn to_watch<'a>(matches: &'a [Match], live: Option<&'a Live>, now: i64) -> Option<&'a Match> {
    match live {
        Some(l) if l.ended == 0 && l.shown(now) => Some(&l.m),
        _ => next(matches, live, now).filter(|m| m.time_known && !m.event.is_empty() && now >= m.at),
    }
}

/// Trận sắp tới, bỏ qua trận đã có kết quả.
pub fn next<'a>(matches: &'a [Match], live: Option<&Live>, now: i64) -> Option<&'a Match> {
    matches.iter().find(|m| !m.over(now) && !live.is_some_and(|l| l.ended > 0 && l.m.same(m)))
}

/// Dòng dưới tỉ số, từ tên trạng thái và đồng hồ của ESPN.
pub fn status(name: &str, clock: &str, pens: Option<[u32; 2]>) -> Status {
    match (name, pens) {
        ("STATUS_SHOOTOUT" | "STATUS_FINAL_PEN", Some([a, b])) => Status::Penalties(a, b),
        ("STATUS_HALFTIME", _) => Status::HalfTime,
        ("STATUS_FULL_TIME" | "STATUS_FINAL", _) => Status::FullTime,
        ("STATUS_FINAL_AET" | "STATUS_FINAL_PEN", _) => Status::ExtraTime,
        ("STATUS_ABANDONED" | "STATUS_SUSPENDED", _) => Status::Stopped,
        _ => Status::Clock(clock.replace("'+", "+")), // 90'+5' thành 90+5'
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KICK: i64 = 1_798_893_000;
    fn m(event: &str, at: i64) -> Match {
        Match { at, time_known: true, home: false, opponent_id: event.into(), opponent: "Brighton".into(), league: "FA Cup".into(), event: event.into() }
    }
    fn live(at: i64, ended: i64, seen: i64) -> Live { Live { m: m("1", at), score: [0, 1], status: Status::Clock("30'".into()), seen, ended } }

    #[test]
    fn a_match_from_kick_off_to_the_next_one() {
        let list = [m("1", KICK), m("2", KICK + 6 * 86400)];
        let min = |n: i64| KICK + n * 60;
        assert_eq!(to_watch(&list, None, KICK - 1), None); // chưa tới giờ thì không hỏi
        assert_eq!(to_watch(&list, None, KICK).unwrap().event, "1");
        assert_eq!(to_watch(&list, None, min(20)).unwrap().event, "1"); // đá muộn: vẫn hỏi, chưa có tỉ số
        // Hiệp phụ quá 130 phút: lịch đã bỏ trận này nhưng vẫn theo.
        let playing = live(KICK, 0, min(139));
        assert_eq!(to_watch(&list[1..], Some(&playing), min(140)).unwrap().event, "1");
        assert!(playing.shown(min(140)) && !playing.shown(min(241)));
        // Hết trận ở phút 115: ngừng hỏi ngay, giữ kết quả 30 phút, rồi sang trận kế dù chưa quá 130 phút.
        let done = live(KICK, min(95), min(95));
        assert_eq!(to_watch(&list, Some(&done), min(96)), None);
        assert!(done.shown(min(124)) && !done.shown(min(125)));
        assert_eq!(next(&list, Some(&done), min(125)).unwrap().event, "2");
        // Kết quả cũ không cản trận sau.
        assert_eq!(to_watch(&list, Some(&done), KICK + 6 * 86400).unwrap().event, "2");
        // Không hỏi được lần nào: giữ trận tới 130 phút rồi sang trận kế.
        assert_eq!(next(&list, None, min(129)).unwrap().event, "1");
        assert_eq!(next(&list, None, min(130)).unwrap().event, "2");
    }

    #[test]
    fn words_under_the_score() {
        assert_eq!(status("STATUS_FIRST_HALF", "45'+2'", None), Status::Clock("45+2'".into()));
        assert_eq!(status("STATUS_HALFTIME", "45'", None), Status::HalfTime);
        assert_eq!(status("STATUS_FINAL_PEN", "120'", Some([4, 3])), Status::Penalties(4, 3));
        assert_eq!(status("STATUS_FULL_TIME", "90'", None), Status::FullTime);
        let l = live(KICK, 0, KICK + 1800);
        assert_eq!((l.status(KICK + 2100), l.status(KICK + 2101)), (&Status::Clock("30'".into()), &Status::Lost));
        assert_eq!(Live::from_text(&l.to_text()), Some(l));
        assert_eq!(Live::from_text("hỏng"), None);
    }
}
