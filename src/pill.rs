//! Thanh: nền tối trước trận, hai màu áo khi đá, và các khung hình nối hai kiểu. Số đo tính theo màn hình 100%.
use crate::draw::{Picture, R};

const WHITE: u32 = 0xF4F5F7;
const DARK: u32 = 0x15171B;
const EDGE: u32 = 0x383B41;
const SOFT: u32 = 0xB4BAC3;
const CORAL: u32 = 0xFF6A6A;
const TALL: f32 = 48.0;
const SLANT: f32 = 22.0;
const ROLL: f32 = 22.0; // quãng một con số trượt, đủ để khuất hẳn khỏi ô của nó
const CELL: [f32; 2] = [4.0, 28.0]; // ô của con số: từ mép trên tới ngay trên dòng phút
const DIGIT: f32 = 11.4; // ô rộng bằng số 0: số 1 hẹp hơn, không có ô thì 0 thành 1 làm xê dịch cả dòng
const GAP: f32 = 10.8; // từ giữa gạch nối tới ô của con số

/// Những gì thanh cần để vẽ một trận. Đội nhà đứng trước.
#[derive(Default)]
pub struct Scene {
    pub notice: String, // chưa có trận nào thì chỉ có dòng này
    pub names: [String; 2],
    pub ours: usize,
    pub crests: [Option<Picture>; 2],
    pub info: [String; 2],
    pub score: Option<[u32; 2]>,
    pub status: String,
    pub shirts: [u32; 2],
}

/// Một thời điểm: mỗi số đi từ 0 tới 1, riêng `pop` là cỡ của tỉ số và `roll` vượt quá 1 một chút lúc nhún.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub info: f32,
    pub part: f32, // hai đội tách ra hai đầu
    pub score: f32,
    pub pop: f32,
    pub roll: f32, // số cũ trượt xuống nhường chỗ cho số mới
    pub shirts: f32,
    pub flood: [f32; 2], // màu đội vừa ghi bàn tràn qua giữa
    pub veil: f32,       // màn tối che để đổi sang trận khác
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Enter,
    Goal(usize),
    Fix, // tỉ số bị sửa: VAR hủy bàn
    Leave,
}

fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn blend(a: u32, b: u32, t: f32) -> u32 { [16, 8, 0].iter().fold(0, |all, k| all | (mix((a >> k & 255) as f32, (b >> k & 255) as f32, t).round() as u32) << k) }
fn with(color: u32, alpha: f32) -> u32 { ((alpha.clamp(0.0, 1.0) * 255.0).round() as u32) << 24 | color }
/// Phần đã đi của quãng từ giây `a` tới giây `b`.
fn span(t: f32, a: f32, b: f32) -> f32 { ((t - a) / (b - a)).clamp(0.0, 1.0) }
/// Khởi hành và dừng đều êm.
fn ease(x: f32) -> f32 { if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (2.0 - 2.0 * x).powi(3) / 2.0 } }
/// Vượt quá đích một chút rồi về.
fn spring(x: f32) -> f32 { 1.0 + 2.70158 * (x - 1.0).powi(3) + 1.70158 * (x - 1.0).powi(2) }
/// Con số trượt từ giây `a`: nửa giây tới nơi, rồi 0,3 giây nhún quá xuống 2 điểm và về, nối nhau không đổi tốc độ.
fn roll(t: f32, a: f32) -> f32 {
    const DEEP: f32 = 3.45 / ROLL;
    let (x, u) = (span(t, a, a + 0.5), span(t, a + 0.5, a + 0.8));
    let speed = DEEP * std::f32::consts::PI * 0.5 / 0.3; // lúc chạm đáy
    x * x * (3.0 - 2.0 * x) + speed * x * x * (x - 1.0) + DEEP * (std::f32::consts::PI * u).sin() * (1.0 - u)
}

impl Frame {
    pub const BEFORE: Frame = Frame { info: 1.0, part: 0.0, score: 0.0, pop: 1.0, roll: 1.0, shirts: 0.0, flood: [0.0; 2], veil: 0.0 };
    pub const PLAYING: Frame = Frame { info: 0.0, part: 1.0, score: 1.0, pop: 1.0, roll: 1.0, shirts: 1.0, flood: [0.0; 2], veil: 0.0 };
}

impl Move {
    pub fn length(self) -> f32 {
        match self { Move::Enter => 2.6, Move::Goal(_) => 1.55, Move::Fix => 0.8, Move::Leave => 1.9 }
    }

    /// Khung hình ở giây `t`; true là đã sang cảnh mới.
    pub fn at(self, t: f32) -> (Frame, bool) {
        match self {
            Move::Enter => (Frame {
                info: 1.0 - ease(span(t, 0.0, 0.5)),
                part: ease(span(t, 0.35, 1.3)),
                score: span(t, 1.15, 1.4),
                pop: mix(0.5, 1.0, spring(span(t, 1.15, 1.7))),
                shirts: ease(span(t, 1.45, 2.6)),
                ..Frame::BEFORE
            }, true),
            Move::Goal(side) => {
                // Số chỉ trượt khi màu đã phủ kín phần giữa, và màu chỉ rút khi số đã gần đứng yên.
                let mut f = Frame { roll: roll(t, 0.35), ..Frame::PLAYING };
                f.flood[side] = ease(span(t, 0.0, 0.45)) - ease(span(t, 1.05, 1.55));
                (f, true)
            }
            Move::Fix => (Frame { roll: roll(t, 0.0), ..Frame::PLAYING }, true),
            Move::Leave if t < 1.3 => (Frame { shirts: 1.0 - ease(span(t, 0.0, 0.7)), score: 1.0 - span(t, 0.4, 0.7), info: 0.0, part: 1.0 - ease(span(t, 0.55, 1.3)), veil: span(t, 0.95, 1.3), ..Frame::BEFORE }, false),
            Move::Leave => (Frame { veil: 1.0 - span(t, 1.4, 1.9), ..Frame::BEFORE }, true),
        }
    }
}

struct Sizes { name: [f32; 2], bold: [f32; 2], dash: f32, info: f32, middle: f32, closed: f32, open: f32 }

impl Scene {
    /// `was`: cảnh trước khi tỉ số đổi, và phần đã trượt; bề rộng đi dần từ cảnh đó sang.
    fn sizes(&self, was: Option<(&Scene, f32)>) -> Sizes {
        let ruler = Picture::new(1, 1);
        let long = |s: &str, size: f32, strong: bool| ruler.measure(s, size * 4.0, strong) / 4.0;
        let bold = [0, 1].map(|i| long(&self.names[i], 15.0, true).min(150.0));
        let name = [0, 1].map(|i| if i == self.ours { bold[i] } else { long(&self.names[i], 15.0, false).min(150.0) });
        let (dash, info) = (long("–", 15.0, false), long(&self.info[0], 13.0, true).max(long(&self.info[1], 11.0, false)));
        let middle = |a: &Scene| long(&a.status, 11.0, false).max(88.0);
        let middle = was.map_or_else(|| middle(self), |(old, t)| mix(middle(old), middle(self), t.min(1.0)));
        let closed = 14.0 + 24.0 + 9.0 + name[0] + 4.0 + dash + 4.0 + name[1] + 9.0 + 24.0 + 22.0 + info + 20.0;
        let open = (9.0 + 32.0 + 8.0) * 2.0 + bold[0] + bold[1] + 42.0 * 2.0 + middle;
        Sizes { name, bold, dash, info, middle, closed, open }
    }

    /// Bề rộng lúc nghỉ của khung này.
    pub fn width(&self, f: &Frame) -> f32 {
        let z = self.sizes(None);
        mix(z.closed, z.open, f.part)
    }

    /// Vẽ ở tỉ lệ `s`; `was` là cảnh có tỉ số cũ đang trượt đi, `width` để nối hai cảnh rộng khác nhau.
    pub fn draw(&self, f: &Frame, was: Option<&Scene>, width: Option<f32>, s: f32) -> Picture {
        if !self.notice.is_empty() {
            let wide = Picture::new(1, 1).measure(&self.notice, 15.0 * s, true) / s;
            let p = Picture::new(((wide + 40.0) * s).ceil() as i32, (TALL * s).ceil() as i32);
            ground(&p, 0.0, s);
            p.text(&self.notice, 15.0 * s, true, with(WHITE, 1.0), R { x: 20.0 * s, y: 13.0 * s, w: wide * s + 2.0, h: 22.0 * s }, false);
            return p;
        }
        let was = was.filter(|_| f.roll != 1.0);
        let z = self.sizes(was.map(|old| (old, f.roll)));
        let p = Picture::new((width.unwrap_or(mix(z.closed, z.open, f.part)) * s).ceil() as i32, (TALL * s).ceil() as i32);
        let w = p.w as f32 / s;
        let at = |x: f32, y: f32, w: f32, h: f32| R { x: x * s, y: y * s, w: w * s, h: h * s };
        ground(&p, f.shirts, s);

        // Chỗ của phần giữa khi đã tách.
        let start = 9.0 + 32.0 + 8.0 + z.bold[0] + 42.0;
        let end = start + z.middle;
        if f.shirts > 0.0 {
            let (x, y) = (start - 10.0, end + 10.0);
            let left = mix(mix(0.0, x, f.shirts), y + SLANT, f.flood[0]);
            let right = mix(mix(w, y, f.shirts), x - SLANT, f.flood[1]);
            let box100 = || R { x: 0.0, y: 0.0, w: 100.0 * s, h: 100.0 * s };
            let one = || p.shape(&[&[[-1.0, -1.0], [left, 0.0], [left - SLANT, TALL], [-1.0, TALL + 1.0]]], box100(), with(self.shirts[0], 1.0));
            let two = || p.shape(&[&[[right + SLANT, 0.0], [w + 1.0, -1.0], [w + 1.0, TALL + 1.0], [right, TALL]]], box100(), with(self.shirts[1], 1.0));
            if f.flood[0] > 0.0 { two(); one(); } else { one(); two(); }
        }

        // Hai đội: từ cạnh nhau bên trái tới mỗi đội một đầu.
        let crest = mix(24.0, 32.0, f.part);
        let first = 14.0 + 24.0 + 9.0;
        let dash = first + z.name[0] + 4.0;
        let second = dash + z.dash + 4.0;
        let crest_x = [mix(14.0, 9.0, f.part), mix(second + z.name[1] + 9.0, z.open - 9.0 - 32.0, f.part)];
        let name_x = [mix(first, 9.0 + 32.0 + 8.0, f.part), mix(second, end + 42.0, f.part)];
        for i in [0, 1] {
            if let Some(c) = &self.crests[i] { p.contain(c, at(crest_x[i], (TALL - crest) / 2.0, crest, crest)); }
            // Trước trận tên đối thủ nét thường, vào trận thì đậm như MU; đổi nét lúc đang lướt nhanh nhất nên không thấy giật.
            let strong = i == self.ours || f.part >= 0.5;
            p.text(&self.names[i], 15.0 * s, strong, with(WHITE, 1.0), at(name_x[i], 13.0, if strong { z.bold[i] } else { z.name[i] } + 2.0, 22.0), false);
        }
        if f.info > 0.0 {
            p.text("–", 15.0 * s, false, with(WHITE, f.info), at(dash, 13.0, z.dash + 2.0, 22.0), false);
            let x = w - 20.0 - z.info - 4.0;
            p.text(&self.info[0], 13.0 * s, true, with(CORAL, f.info), at(x, 6.0, z.info + 4.0, 19.0), true);
            p.text(&self.info[1], 11.0 * s, false, with(SOFT, f.info), at(x, 25.0, z.info + 4.0, 17.0), true);
        }
        if f.score > 0.0 {
            if let Some(new) = self.score { tally(&p, was.and_then(|old| old.score).unwrap_or(new), new, f, (start + end) / 2.0, s); }
            let soft = if f.flood[0] + f.flood[1] > 0.0 { WHITE } else { SOFT };
            let status = &was.filter(|_| f.roll < 0.5).unwrap_or(self).status;
            let wide = p.measure(status, 11.0 * s, false) / s;
            p.text(status, 11.0 * s, false, with(soft, f.score), at((start + end - wide) / 2.0, 28.08, wide + 2.0, 17.6), false);
        }
        if f.veil > 0.0 { inside(&p, with(DARK, f.veil), s); }
        p
    }
}

/// Tỉ số, canh giữa ở `middle`. Số nào đổi từ `old` sang `new` thì riêng số đó trượt trong ô của nó; gạch nối và số
/// kia đứng yên, chỉ đi dần sang bên khi thêm hay bớt một chữ số.
fn tally(p: &Picture, old: [u32; 2], new: [u32; 2], f: &Frame, middle: f32, s: f32) {
    let wide = |n: u32| if n < 10 { DIGIT } else { p.measure(&n.to_string(), 80.0, true) / 4.0 - 6.75 }; // 6,75: lề GDI+ tự thêm
    let side = |[a, b]: [u32; 2]| (wide(a) - wide(b)) / 2.0;
    let dash = middle + mix(side(old), side(new), f.roll.min(1.0)) * f.pop;
    let size = 20.0 * f.pop;
    let text = |text: &str, x: f32, down: f32, alpha: f32| {
        let wide = p.measure(text, size * s, true) / s;
        p.text(text, size * s, true, with(WHITE, f.score * alpha), R { x: (x - wide / 2.0) * s, y: (17.0 - size * 0.72 + down) * s, w: (wide + 2.0) * s, h: size * 1.6 * s }, false);
    };
    text("–", dash, 0.0, 1.0);
    for (i, way) in [(0, -1.0), (1, 1.0)] {
        let number = |n: u32, down: f32, alpha: f32| text(&n.to_string(), dash + way * (GAP + wide(n) / 2.0) * f.pop, down, alpha);
        if old[i] == new[i] { number(new[i], 0.0, 1.0); continue; }
        p.within(R { x: 0.0, y: CELL[0] * s, w: p.w as f32, h: (CELL[1] - CELL[0]) * s }, || {
            number(old[i], ROLL * f.roll, 1.0 - span(f.roll, 0.1, 0.9));
            number(new[i], ROLL * (f.roll - 1.0), span(f.roll, 0.05, 0.5));
        });
    }
}

/// Nền tối có viền mảnh; viền nhạt dần khi màu áo tràn vào.
fn ground(p: &Picture, shirts: f32, s: f32) {
    p.fill(R { x: 0.0, y: 0.0, w: p.w as f32, h: p.h as f32 }, with(blend(EDGE, DARK, shirts), 1.0));
    inside(p, with(DARK, 1.0), s);
}

fn inside(p: &Picture, color: u32, s: f32) { p.capsule(R { x: s, y: s, w: p.w as f32 - 2.0 * s, h: p.h as f32 - 2.0 * s }, color); }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_move_starts_and_ends_where_the_pill_rests() {
        let near = |a: Frame, b: Frame| [a.info - b.info, a.part - b.part, a.score - b.score, a.pop - b.pop, a.roll - b.roll, a.shirts - b.shirts, a.flood[0] - b.flood[0], a.flood[1] - b.flood[1], a.veil - b.veil].iter().all(|d| d.abs() < 0.001);
        for (way, from, to) in [(Move::Enter, Frame::BEFORE, Frame::PLAYING), (Move::Goal(1), Frame { roll: 0.0, ..Frame::PLAYING }, Frame::PLAYING), (Move::Fix, Frame { roll: 0.0, ..Frame::PLAYING }, Frame::PLAYING), (Move::Leave, Frame::PLAYING, Frame::BEFORE)] {
            let first = way.at(0.0).0;
            // Tỉ số chưa hiện thì cỡ của nó không quan trọng.
            assert!(near(Frame { pop: if first.score == 0.0 { from.pop } else { first.pop }, ..first }, from), "{way:?} {first:?}");
            assert!(near(way.at(way.length()).0, to), "{way:?} {:?}", way.at(way.length()).0);
        }
        // Đổi trận chỉ khi màn tối đã kín.
        assert_eq!((Move::Leave.at(1.2999).0.veil > 0.99, Move::Leave.at(1.3).0.veil), (true, 1.0));
    }

    #[test]
    fn the_number_rolls_while_the_shirt_covers_the_middle() {
        let all: Vec<Frame> = (0..=155).map(|i| Move::Goal(0).at(i as f32 / 100.0).0).collect();
        assert!(all.iter().all(|f| f.pop == 1.0 && f.roll < 1.1));
        assert!(all.iter().filter(|f| f.roll > 0.0 && f.roll < 0.99).all(|f| f.flood[0] > 0.95));
        assert!(all.iter().filter(|f| f.roll > 0.05 && f.roll < 0.95).count() > 30, "phải đủ lâu để thấy số trượt");
        assert!(all.windows(2).all(|w| (w[1].roll - w[0].roll).abs() * ROLL < 1.0), "không khung nào nhảy quá một điểm trong 0,01 giây");
        assert!((0..=80).all(|i| Move::Fix.at(i as f32 / 100.0).0.flood == [0.0; 2]));
    }

    fn scene(score: [u32; 2]) -> Scene {
        Scene { names: ["MU".into(), "Brighton".into()], score: Some(score), status: "90+5'".into(), shirts: [0xB3141B, 0x0057B8], ..Scene::default() }
    }
    /// Các điểm khác nhau giữa hai hình, tính theo điểm của màn hình 100%.
    fn changed(a: &Picture, b: &Picture, s: f32) -> Vec<[f32; 2]> {
        assert_eq!((a.w, a.h), (b.w, b.h));
        (0..a.h).flat_map(|y| (0..a.w).map(move |x| (x, y))).filter(|&(x, y)| a.pixel(x, y) != b.pixel(x, y)).map(|(x, y)| [x as f32 / s, y as f32 / s]).collect()
    }
    fn middle(p: &Picture, a: &Scene, s: f32) -> f32 { let z = a.sizes(None); assert_eq!(p.w, (z.open * s).ceil() as i32); 91.0 + z.bold[0] + z.middle / 2.0 }

    #[test]
    fn only_the_changed_number_moves_and_stays_in_its_cell() {
        crate::draw::start();
        let rest = |score, s| scene(score).draw(&Frame::PLAYING, None, None, s);
        // Bàn thắng hai bên, VAR hủy bàn, cả hai số cùng đổi, thêm và bớt một chữ số.
        for (old, new, s) in [([0, 0], [1, 0]), ([0, 0], [0, 1]), ([1, 1], [1, 0]), ([0, 1], [1, 2]), ([9, 0], [10, 0]), ([10, 9], [9, 10])].iter().flat_map(|&(a, b)| [1.0, 1.25, 2.0].map(|s| (a, b, s))) {
            let (from, to) = (scene(old), scene(new));
            let at = |t: f32| to.draw(&Move::Fix.at(t).0, Some(&from), None, s);
            assert!(changed(&at(0.0), &rest(old, s), s).is_empty(), "{old:?} {new:?}: khung đầu phải là tỉ số cũ");
            assert!(changed(&at(0.8), &rest(new, s), s).is_empty(), "{old:?} {new:?}: khung cuối phải là tỉ số mới");
            let (start, center) = (rest(old, s), middle(&rest(old, s), &from, s));
            let same_width = old.map(|n| n > 9) == new.map(|n| n > 9);
            for i in 1..8 {
                let moving = changed(&at(i as f32 / 10.0), &start, s);
                assert!(i > 5 || !moving.is_empty());
                for [x, y] in moving {
                    assert!((CELL[0]..CELL[1]).contains(&y) && (x - center).abs() < 44.0, "{old:?} {new:?} ra ngoài ô: {x} {y}");
                    let side = if x < center - GAP + 1.5 { 0 } else if x > center + GAP - 1.5 { 1 } else { 2 };
                    assert!(!same_width || side < 2 && old[side] != new[side], "{old:?} {new:?} động vào chỗ đứng yên: {x} {y}");
                }
            }
        }
    }

    #[test]
    fn a_wider_score_slides_over_without_a_jump() {
        crate::draw::start();
        const S: f32 = 2.0;
        // Chỗ của gạch nối: hàng giữa của gạch, tính từ con số đứng yên bên phải.
        let (from, to) = (scene([9, 0]), scene([10, 0]));
        let center = middle(&from.draw(&Frame::PLAYING, None, None, S), &from, S);
        let edge = |t: f32| {
            let p = to.draw(&Move::Fix.at(t).0, Some(&from), None, S);
            (0..p.w).rev().find(|&x| (x as f32 / S - center).abs() < 44.0 && (20..50).any(|y| p.pixel(x, y) & 0xFF > 0x90)).unwrap() as f32 / S
        };
        let all: Vec<f32> = (0..=40).map(|i| edge(i as f32 / 50.0)).collect();
        assert!(all.windows(2).all(|w| w[1] >= w[0] - 0.01 && w[1] - w[0] <= 1.0), "{all:?}");
        assert!(all[40] - all[0] > 3.0, "{all:?}");
    }
}
