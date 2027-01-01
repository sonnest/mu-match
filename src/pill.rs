//! Thanh: nền tối trước trận, hai màu áo khi đá, và các khung hình nối hai kiểu. Số đo tính theo màn hình 100%.
use crate::draw::{Picture, R};

const WHITE: u32 = 0xF4F5F7;
const DARK: u32 = 0x15171B;
const EDGE: u32 = 0x383B41;
const SOFT: u32 = 0xB4BAC3;
const CORAL: u32 = 0xFF6A6A;
const TALL: f32 = 48.0;
const SLANT: f32 = 22.0;

/// Những gì thanh cần để vẽ một trận. Đội nhà đứng trước.
#[derive(Default)]
pub struct Scene {
    pub notice: String, // chưa có trận nào thì chỉ có dòng này
    pub names: [String; 2],
    pub ours: usize,
    pub crests: [Option<Picture>; 2],
    pub info: [String; 2],
    pub score: String,
    pub status: String,
    pub shirts: [u32; 2],
}

/// Một thời điểm: mỗi số đi từ 0 tới 1, riêng `pop` là cỡ của tỉ số.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub info: f32,
    pub part: f32, // hai đội tách ra hai đầu
    pub score: f32,
    pub pop: f32,
    pub shirts: f32,
    pub flood: [f32; 2], // màu đội vừa ghi bàn tràn qua giữa
    pub veil: f32,       // màn tối che để đổi sang trận khác
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move { Enter, Goal(usize), Leave }

fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn blend(a: u32, b: u32, t: f32) -> u32 { [16, 8, 0].iter().fold(0, |all, k| all | (mix((a >> k & 255) as f32, (b >> k & 255) as f32, t).round() as u32) << k) }
fn with(color: u32, alpha: f32) -> u32 { ((alpha.clamp(0.0, 1.0) * 255.0).round() as u32) << 24 | color }
/// Phần đã đi của quãng từ giây `a` tới giây `b`.
fn span(t: f32, a: f32, b: f32) -> f32 { ((t - a) / (b - a)).clamp(0.0, 1.0) }
/// Khởi hành và dừng đều êm.
fn ease(x: f32) -> f32 { if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (2.0 - 2.0 * x).powi(3) / 2.0 } }
/// Vượt quá đích một chút rồi về.
fn spring(x: f32) -> f32 { 1.0 + 2.70158 * (x - 1.0).powi(3) + 1.70158 * (x - 1.0).powi(2) }

impl Frame {
    pub const BEFORE: Frame = Frame { info: 1.0, part: 0.0, score: 0.0, pop: 1.0, shirts: 0.0, flood: [0.0; 2], veil: 0.0 };
    pub const PLAYING: Frame = Frame { info: 0.0, part: 1.0, score: 1.0, pop: 1.0, shirts: 1.0, flood: [0.0; 2], veil: 0.0 };
}

impl Move {
    pub fn length(self) -> f32 {
        match self { Move::Enter => 2.6, Move::Goal(_) => 1.3, Move::Leave => 1.9 }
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
                let mut f = Frame { pop: if t < 0.4 { 1.0 } else { mix(1.5, 1.0, spring(span(t, 0.4, 0.9))) }, ..Frame::PLAYING };
                f.flood[side] = ease(span(t, 0.0, 0.45)) - ease(span(t, 0.75, 1.3));
                (f, t >= 0.4)
            }
            Move::Leave if t < 1.3 => (Frame { shirts: 1.0 - ease(span(t, 0.0, 0.7)), score: 1.0 - span(t, 0.4, 0.7), info: 0.0, part: 1.0 - ease(span(t, 0.55, 1.3)), veil: span(t, 0.95, 1.3), ..Frame::BEFORE }, false),
            Move::Leave => (Frame { veil: 1.0 - span(t, 1.4, 1.9), ..Frame::BEFORE }, true),
        }
    }
}

struct Sizes { name: [f32; 2], bold: [f32; 2], dash: f32, info: f32, middle: f32, closed: f32, open: f32 }

impl Scene {
    fn sizes(&self) -> Sizes {
        let ruler = Picture::new(1, 1);
        let long = |s: &str, size: f32, strong: bool| ruler.measure(s, size * 4.0, strong) / 4.0;
        let bold = [0, 1].map(|i| long(&self.names[i], 15.0, true).min(150.0));
        let name = [0, 1].map(|i| if i == self.ours { bold[i] } else { long(&self.names[i], 15.0, false).min(150.0) });
        let (dash, info) = (long("–", 15.0, false), long(&self.info[0], 13.0, true).max(long(&self.info[1], 11.0, false)));
        let middle = long(&self.score, 20.0, true).max(long(&self.status, 11.0, false)).max(88.0);
        let closed = 14.0 + 24.0 + 9.0 + name[0] + 4.0 + dash + 4.0 + name[1] + 9.0 + 24.0 + 22.0 + info + 20.0;
        let open = (9.0 + 32.0 + 8.0) * 2.0 + bold[0] + bold[1] + 42.0 * 2.0 + middle;
        Sizes { name, bold, dash, info, middle, closed, open }
    }

    /// Bề rộng lúc nghỉ của khung này.
    pub fn width(&self, f: &Frame) -> f32 {
        let z = self.sizes();
        mix(z.closed, z.open, f.part)
    }

    /// Vẽ ở tỉ lệ `s`; `width` để nối hai cảnh rộng khác nhau.
    pub fn draw(&self, f: &Frame, width: Option<f32>, s: f32) -> Picture {
        if !self.notice.is_empty() {
            let wide = Picture::new(1, 1).measure(&self.notice, 15.0 * s, true) / s;
            let p = Picture::new(((wide + 40.0) * s).ceil() as i32, (TALL * s).ceil() as i32);
            ground(&p, 0.0, s);
            p.text(&self.notice, 15.0 * s, true, with(WHITE, 1.0), R { x: 20.0 * s, y: 13.0 * s, w: wide * s + 2.0, h: 22.0 * s }, false);
            return p;
        }
        let z = self.sizes();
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
            let centered = |text: &str, size: f32, strong: bool, color: u32, y: f32| {
                let wide = p.measure(text, size * s, strong) / s;
                p.text(text, size * s, strong, color, at((start + end - wide) / 2.0, y - size * 0.72, wide + 2.0, size * 1.6), false);
            };
            centered(&self.score, 20.0 * f.pop, true, with(WHITE, f.score), 17.0);
            let soft = if f.flood[0] + f.flood[1] > 0.0 { WHITE } else { SOFT };
            centered(&self.status, 11.0, false, with(soft, f.score), 36.0);
        }
        if f.veil > 0.0 { inside(&p, with(DARK, f.veil), s); }
        p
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
        let near = |a: Frame, b: Frame| [a.info - b.info, a.part - b.part, a.score - b.score, a.pop - b.pop, a.shirts - b.shirts, a.flood[0] - b.flood[0], a.flood[1] - b.flood[1], a.veil - b.veil].iter().all(|d| d.abs() < 0.001);
        for (way, from, to) in [(Move::Enter, Frame::BEFORE, Frame::PLAYING), (Move::Goal(1), Frame::PLAYING, Frame::PLAYING), (Move::Leave, Frame::PLAYING, Frame::BEFORE)] {
            let first = way.at(0.0).0;
            // Tỉ số chưa hiện thì cỡ của nó không quan trọng.
            assert!(near(Frame { pop: if first.score == 0.0 { from.pop } else { first.pop }, ..first }, from), "{way:?} {first:?}");
            assert!(near(way.at(way.length()).0, to), "{way:?} {:?}", way.at(way.length()).0);
        }
        // Đổi trận chỉ khi màn tối đã kín.
        assert_eq!((Move::Leave.at(1.2999).0.veil > 0.99, Move::Leave.at(1.3).0.veil), (true, 1.0));
    }
}
