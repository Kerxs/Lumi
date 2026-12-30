//! 液态玻璃 as a picture, for the system whose own interface cannot bend what lies under a pane
//! (HarmonyOS, iOS before 26): from a picture of what is under it, the pane as the other apps draw it. The
//! same shapes and numbers as Glass.kt of the Android app, which is made from Backdrop's lens
//! (github.com/Kyant0/AndroidLiquidGlass, Copyright 2025 Kyant, Apache License 2.0).

use serde_json::Value;

/// How much white lies over the light, in the dark look and in the light one, whose dark words need more:
/// 标准, 极致. One recipe measured on a phone's control centre, the same in Glass.kt and glass.rs.
const OWN: [(f32, f32); 2] = [(0.28, 0.68), (0.20, 0.62)];
/// The bar and the strip are clear: what goes on under them stays sharp, only this much of a grey (in the light look
/// of white) lies over it, and their edge parts the colours a little. Measured on the picture of a bar the user chose.
const CLEAR_OWN: [f32; 2] = [0.72, 0.6];
const CLEAR_GREY: f32 = 0.21;
const CLEAR_SOFT: f32 = 0.8;
const CLEAR_SPLIT: f32 = 0.4;
/// The edge's width and from how far inside it shows things (dp).
const BAND: f32 = 14.0;
const BEND: f32 = 22.0;
/// How far the edge parts the colours, and how strongly it shows them.
const SPLIT: f32 = 0.1;
const KEEP: f32 = 0.9;
/// How soft the middle and the edge show things (standard deviations in dp): frosted up to the very edge.
const FROST: f32 = 16.0;
const EDGE: f32 = 11.0;
/// The saturation of the light.
const LIVELY: f32 = 1.9;
/// In the dark look bright light is taken down before the white comes over it: it would swallow white words.
const CALM: f32 = 0.92;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// The bar with the tabs.
    Bar,
    /// A strip across the top of the window: only its lower edge is one of glass.
    Strip,
    /// A dialog, whose texts are read: a little more of its own colour.
    Dialog,
}

/// The pane, in pixels of the picture under it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    /// Pixels per dp.
    pub unit: f32,
    /// 1 标准, 2 极致.
    pub level: usize,
    pub kind: Kind,
    /// The colour of its look, 0xRRGGBB: a dark one or a light one.
    pub tint: u32,
}

/// The largest side of a picture in pixels.
const MAX_SIDE: f32 = 4000.0;

/// `{"x","y","width","height","radius","unit","level","kind":"bar"|"strip"|"dialog","tint"}`.
/// None: a number is missing or makes no sense.
pub fn parse(json: &str) -> Option<Pane> {
    let v: Value = serde_json::from_str(json).ok()?;
    let num = |k: &str| v[k].as_f64().map(|n| n as f32).filter(|n| n.is_finite());
    let p = Pane {
        x: num("x")?,
        y: num("y")?,
        width: num("width")?,
        height: num("height")?,
        radius: num("radius")?.max(0.0),
        unit: num("unit")?,
        level: num("level")? as usize,
        kind: match v["kind"].as_str()? {
            "bar" => Kind::Bar,
            "strip" => Kind::Strip,
            "dialog" => Kind::Dialog,
            _ => return None,
        },
        tint: crate::palette::parse(v["tint"].as_str()?)?,
    };
    let sizes = [p.width, p.height].iter().all(|s| *s >= 1.0 && *s <= MAX_SIDE);
    (sizes && p.unit > 0.1 && p.unit <= 8.0 && (1..=2).contains(&p.level)).then_some(p)
}

struct Picture {
    width: usize,
    height: usize,
    /// Red, green, blue, 0 to 1, row by row.
    rgb: Vec<[f32; 3]>,
}

impl Picture {
    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let x = x.clamp(0.0, (self.width - 1) as f32);
        let y = y.clamp(0.0, (self.height - 1) as f32);
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let (k, l) = ((i + 1).min(self.width - 1), (j + 1).min(self.height - 1));
        let row = |j: usize| {
            let (a, b) = (self.rgb[j * self.width + i], self.rgb[j * self.width + k]);
            [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * fx)
        };
        let (a, b) = (row(j), row(l));
        [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * fy)
    }

    /// The same picture with one pixel for each `n` x `n`.
    fn smaller(&self, n: usize) -> Picture {
        let (width, height) = (self.width.div_ceil(n), self.height.div_ceil(n));
        let mut rgb = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0.0f32; 3];
                let mut count = 0.0;
                for row in y * n..((y + 1) * n).min(self.height) {
                    for p in &self.rgb[row * self.width + x * n..row * self.width + ((x + 1) * n).min(self.width)] {
                        (0..3).for_each(|c| sum[c] += p[c]);
                        count += 1.0;
                    }
                }
                rgb.push(sum.map(|s| s / count));
            }
        }
        Picture { width, height, rgb }
    }

    /// Three box blurs one after the other: as good as a Gaussian of this deviation, whatever its size.
    fn soften(&mut self, sigma: f32) {
        let half = ((sigma * sigma * 4.0 + 1.0).sqrt() / 2.0).round() as usize;
        if half == 0 {
            return;
        }
        for _ in 0..3 {
            for (count, length, step, next) in [(self.height, self.width, 1, self.width), (self.width, self.height, self.width, 1)] {
                let mut line = vec![[0.0; 3]; length];
                for n in 0..count {
                    let at = |i: usize| n * next + i * step;
                    for (i, p) in line.iter_mut().enumerate() {
                        *p = self.rgb[at(i)];
                    }
                    let last = length - 1;
                    let mut sum = [0.0f32; 3];
                    for i in 0..=2 * half {
                        let p = line[i.saturating_sub(half).min(last)];
                        (0..3).for_each(|c| sum[c] += p[c]);
                    }
                    for i in 0..length {
                        self.rgb[at(i)] = sum.map(|s| s / (2 * half + 1) as f32);
                        let (add, drop) = (line[(i + half + 1).min(last)], line[i.saturating_sub(half)]);
                        (0..3).for_each(|c| sum[c] += add[c] - drop[c]);
                    }
                }
            }
        }
    }
}

/// How deep a place is inside a rounded box, and the way out of it. `c`: from the box's middle.
fn inside(c: [f32; 2], half: [f32; 2], radius: f32) -> (f32, [f32; 2]) {
    let q = [c[0].abs() - (half[0] - radius), c[1].abs() - (half[1] - radius)];
    let depth = radius - q[0].max(0.0).hypot(q[1].max(0.0)) - q[0].max(q[1]).min(0.0);
    // not where one of them is just 0: there the way out would be aslant along one line of pixels
    let out = if q[0] > 0.0 || q[1] > 0.0 {
        let v = [q[0].max(0.0), q[1].max(0.0)];
        let n = v[0].hypot(v[1]);
        [v[0] / n, v[1] / n]
    } else if q[1] <= q[0] {
        [1.0, 0.0]
    } else {
        [0.0, 1.0]
    };
    (depth, [out[0] * c[0].signum(), out[1] * c[1].signum()])
}

/// The colours an edge parts light into, red to violet: (how much further that one is bent, its share in
/// red, green and blue).
fn spectrum() -> [(f32, [f32; 3]); 15] {
    let mut all = std::array::from_fn(|i| {
        let k = i as f32 / 7.0 - 1.0;
        let near = |c: f32, wide: f32| (1.0 - (k - c).abs() / wide).max(0.0);
        (k, [near(-0.6, 0.75), near(0.0, 0.7), near(0.6, 0.75)])
    });
    for c in 0..3 {
        let sum: f32 = all.iter().map(|(_, tone): &(f32, [f32; 3])| tone[c]).sum();
        all.iter_mut().for_each(|(_, tone)| tone[c] /= sum);
    }
    all
}

/// The pane over `under` (RGBA, `width` pixels a row): its width, height and RGBA pixels, premultiplied,
/// its corners clear. None: `under` is not a picture of that width.
pub fn draw(under: &[u8], width: usize, pane: &Pane) -> Option<(u32, u32, Vec<u8>)> {
    let white = OWN.get(pane.level.checked_sub(1)?)?;
    let height = under.len() / 4 / width.max(1);
    if width == 0 || height == 0 || under.len() != width * height * 4 {
        return None;
    }
    let mut page = Picture {
        width,
        height,
        rgb: under
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| [p[0], p[1], p[2]].map(|b| f32::from(b) / 255.0))
            .collect(),
    };
    let clear = pane.kind != Kind::Dialog;
    let (soft, edge) = if clear { (CLEAR_SOFT, CLEAR_SOFT) } else { (FROST, EDGE) };
    // the middle of a dialog is so soft that a picture of a quarter of the size will do
    let coarse = ((soft * pane.unit / 3.0) as usize).clamp(1, 4);
    let mut frost = page.smaller(coarse);
    frost.soften(soft * pane.unit / coarse as f32);
    page.soften(edge * pane.unit);

    let unit = pane.unit;
    let short = pane.width.min(pane.height) / 2.0;
    let beyond = if pane.kind == Kind::Strip { 40.0 * unit } else { 0.0 };
    let size = [pane.width + 2.0 * beyond, pane.height + beyond];
    let half = [size[0] / 2.0, size[1] / 2.0];
    let radius = pane.radius.min(short).max(unit);
    let band = (BAND * unit).min(short * 0.84);
    let bend = (BEND * unit).min(short * 2.1);
    let dark = pane.tint & 255 <= 128;
    let own = match (clear, dark) {
        (true, _) => CLEAR_OWN[pane.level - 1],
        (false, true) => white.0,
        (false, false) => white.1,
    };
    let tint = if clear && dark { CLEAR_GREY } else { 1.0 };
    let (lively, split) = if clear { (1.0, CLEAR_SPLIT) } else { (LIVELY, SPLIT) };
    let mixed = |v: f32| v + (tint - v) * own;
    // what the edge shows of a place: never more than the same light in the middle, so that over a plain
    // ground the two are alike
    let shown = |v: f32| (v * KEEP).min(mixed(v));

    let spectrum = spectrum();
    let (w, h) = (pane.width.round() as usize, pane.height.round() as usize);
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let at = [x as f32 + 0.5, y as f32 + 0.5];
            let p = [at[0] + beyond, at[1] + beyond];
            let (depth, way) = inside([p[0] - half[0], p[1] - half[1]], half, radius);
            let cover = (depth + 0.5).clamp(0.0, 1.0);
            if cover == 0.0 {
                out.extend([0; 4]);
                continue;
            }
            let place = [pane.x + at[0], pane.y + at[1]];
            let light = frost.at(place[0] / coarse as f32 - 0.5, place[1] / coarse as f32 - 0.5);
            let grey = light[0] * 0.2126 + light[1] * 0.7152 + light[2] * 0.0722;
            // how much edge there is: all of it outside, none where the middle begins
            let s = ((depth / band - 0.25) / 0.75).clamp(0.0, 1.0);
            let rim = 1.0 - s * s * (3.0 - 2.0 * s);
            let calm = if dark && !clear { 1.0 - CALM * grey } else { 1.0 };
            let mut c = [0, 1, 2].map(|i| mixed((grey + (light[i] - grey) * lively).clamp(0.0, 1.0) * calm));
            if depth < band {
                // a quarter circle: flat inside, steep at the very edge
                let t = 1.0 - depth.max(0.0) / band;
                let by = (1.0 - (1.0 - t * t).max(0.0).sqrt()) * bend;
                let mut sum = [0.0f32; 3];
                for (k, tone) in spectrum {
                    let by = by * (1.0 + split * k);
                    let seen = page.at(place[0] - way[0] * by - 0.5, place[1] - way[1] * by - 0.5);
                    (0..3).for_each(|i| sum[i] += seen[i] * tone[i]);
                }
                (0..3).for_each(|i| c[i] = (c[i] - rim * shown(light[i])).max(0.0) + rim * shown(sum[i]));
            }
            if pane.kind != Kind::Strip {
                // a line of light on the edge, strong where that lies level, and a soft one inside of it
                let level = way[1].abs().powi(5);
                let (line, soft) = if dark {
                    (0.06 + 0.5 * level, 0.12 + 0.1 * level)
                } else {
                    (0.7 + 0.3 * level, 0.0)
                };
                let on = (1.0 - depth / (0.7 * unit)).clamp(0.0, 1.0).sqrt() * line;
                let near = (1.0 - depth.max(0.0) / (3.4 * unit)).clamp(0.0, 1.0).powi(2) * soft;
                let less = if clear && dark { 0.6 } else { 1.0 };
                let light = (1.0 - (1.0 - on) * (1.0 - near)) * less;
                c = c.map(|v| v + (1.0 - v) * light);
            }
            let byte = |v: f32| (v.clamp(0.0, 1.0) * cover * 255.0 + 0.5) as u8;
            out.extend([byte(c[0]), byte(c[1]), byte(c[2]), (cover * 255.0 + 0.5) as u8]);
        }
    }
    Some((w as u32, h as u32, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUEST: &str = r##"{"x":10,"y":10,"width":300,"height":100,"radius":50,"unit":1.5,"level":2,"kind":"bar","tint":"#1C1C1C"}"##;
    const WIDTH: usize = 320;
    const HEIGHT: usize = 120;

    /// Black with one white bar across, or all of one grey.
    fn page(bar: Option<std::ops::Range<usize>>, grey: u8) -> Vec<u8> {
        (0..WIDTH * HEIGHT)
            .flat_map(|i| {
                let on = bar.as_ref().is_some_and(|b| b.contains(&(i % WIDTH)));
                let v = if on { 255 } else { grey };
                [v, v, v, 255]
            })
            .collect()
    }

    fn pixel(p: &(u32, u32, Vec<u8>), x: u32, y: u32) -> [u8; 4] {
        let i = ((y * p.0 + x) * 4) as usize;
        [p.2[i], p.2[i + 1], p.2[i + 2], p.2[i + 3]]
    }

    #[test]
    fn a_request_is_checked() {
        let p = parse(REQUEST).unwrap();
        assert_eq!((p.kind, p.level, p.tint), (Kind::Bar, 2, 0x1C1C1C));
        for (old, new) in [
            (r#""level":2"#, r#""level":3"#),
            (r#""width":300"#, r#""width":0"#),
            (r#""unit":1.5"#, r#""unit":0"#),
            ("bar", "card"),
            ("#1C1C1C", "grey"),
            (r#""x":10,"#, ""),
        ] {
            assert_eq!(parse(&REQUEST.replace(old, new)), None, "{new}");
        }
        assert_eq!(parse("{"), None);
        // a picture that is not as wide as said
        assert!(draw(&page(None, 0)[4..], WIDTH, &p).is_none());
        assert!(draw(&[], 0, &p).is_none());
    }

    /// Nothing under it but one colour: that and the white of the pane, and no frame; only the line of light on
    /// its edge, stronger above than at the side.
    #[test]
    fn a_plain_background_takes_no_part() {
        let mut p = parse(REQUEST).unwrap();
        // the page and the cards of each look
        let (dark, light) = ([0x00, 0x11, 0x1C], [0xF5, 0xFA, 0xFF]);
        for (kind, tint, own, grey, calm, grounds) in [
            (Kind::Bar, 0x303030, 0.60, 0.21, 0.0, dark),
            (Kind::Bar, 0xFFFFFF, 0.60, 1.0, 0.0, light),
            (Kind::Dialog, 0x303030, 0.20, 1.0, 0.92, dark),
            (Kind::Dialog, 0xFFFFFF, 0.62, 1.0, 0.0, light),
        ] {
            for under in grounds {
                (p.kind, p.tint) = (kind, tint);
                let d = draw(&page(None, under), WIDTH, &p).unwrap();
                assert_eq!((d.0, d.1, d.2.len()), (300, 100, 300 * 100 * 4));
                assert_eq!(pixel(&d, 0, 0), [0; 4], "round corners");
                let v = f32::from(under) / 255.0;
                let v = v * (1.0 - calm * v);
                let want = (v + (grey - v) * own) * 255.0;
                for (x, y) in [(150, 50), (150, 7), (150, 12), (7, 50), (16, 50)] {
                    let c = pixel(&d, x, y);
                    assert!((c[0] as f32 - want).abs() <= 1.5 && c[0] == c[2], "{x} {y}: {c:?} {want}");
                }
                if tint == 0x303030 {
                    let (above, side) = (pixel(&d, 150, 0)[0], pixel(&d, 0, 50)[0]);
                    assert!(above > side + 30 && side as f32 > want, "{above} {side} {want}");
                }
            }
        }
    }

    /// White under a dark pane, black under a light one: words can still be read.
    #[test]
    fn the_middle_never_swallows_the_words() {
        for (kind, tint, under, words) in [
            (Kind::Dialog, 0x303030, 0xFF, 0xA1A1A6),
            (Kind::Dialog, 0xFFFFFF, 0x11, 0x5F5F63),
            (Kind::Bar, 0x303030, 0xFF, 0xF5F5F5),
            (Kind::Bar, 0xFFFFFF, 0x11, 0x5F5F63),
        ] {
            for level in [1, 2] {
                let p = Pane {
                    kind,
                    tint,
                    level,
                    ..parse(REQUEST).unwrap()
                };
                let d = draw(&page(None, under), WIDTH, &p).unwrap();
                let middle = pixel(&d, 150, 50)[1];
                let contrast = crate::palette::contrast(words, u32::from(middle) * 0x10101);
                assert!(contrast >= 2.4, "{kind:?} {level} {tint:x}: {middle} {contrast}");
            }
        }
    }

    /// Fine stripes under a dialog are gone, up to its very edge.
    #[test]
    fn the_middle_is_quiet_and_the_edge_sharp() {
        let p = Pane {
            kind: Kind::Dialog,
            radius: 28.0,
            tint: 0x303030,
            ..parse(REQUEST).unwrap()
        };
        let under: Vec<u8> = (0..WIDTH * HEIGHT)
            .flat_map(|i| {
                [if (i % WIDTH / 6).is_multiple_of(2) { 255 } else { 0 }; 3]
                    .into_iter()
                    .chain([255])
            })
            .collect();
        for level in [1, 2] {
            let d = draw(&under, WIDTH, &Pane { level, ..p.clone() }).unwrap();
            let range = |y: u32| {
                let row = (100..200).map(|x| pixel(&d, x, y)[1]);
                row.clone().max().unwrap() - row.min().unwrap()
            };
            assert!(range(50) <= 6 && range(2) <= 8, "{level}: {} {}", range(50), range(2));
        }
    }

    /// The edge shows what lies further inside: a white bar there reaches into the edge, its colours a little apart.
    #[test]
    fn the_edge_bends_what_is_under_it() {
        let mut p = parse(REQUEST).unwrap();
        (p.radius, p.level) = (10.0, 2);
        let with = draw(&page(Some(28..60), 0), WIDTH, &p).unwrap();
        let plain = draw(&page(None, 0), WIDTH, &p).unwrap();
        let parted = (0..12).any(|x| pixel(&with, x, 50)[0].abs_diff(pixel(&with, x, 50)[2]) > 8);
        assert!(parted, "no colours at the edge");
        let more = |x: u32| i32::from(pixel(&with, x, 50)[1]) - i32::from(pixel(&plain, x, 50)[1]);
        assert!(
            more(1) > more(8) + 10 && more(45) > 20 && more(200) <= 1,
            "{} {} {}",
            more(1),
            more(8),
            more(45)
        );
    }

    /// Where a round corner begins the straight edge still bends straight inward: stripes that run
    /// across the edge stay whole. One line of pixels there was bent aslant.
    #[test]
    fn no_line_where_the_corners_begin() {
        let mut p = parse(REQUEST).unwrap();
        (p.width, p.height, p.radius, p.level) = (301.0, 101.0, 20.5, 2);
        // darker from top to bottom, the same from left to right
        let under: Vec<u8> = (0..WIDTH * HEIGHT)
            .flat_map(|i| [(i / WIDTH) as u8; 3].into_iter().chain([255]))
            .collect();
        let d = draw(&under, WIDTH, &p).unwrap();
        // the rows that the upper and the lower edge leave alone
        for y in 44..57 {
            for x in 8..d.0 - 8 {
                let (c, want) = (pixel(&d, x, y), pixel(&d, 150, y));
                assert!(c[1].abs_diff(want[1]) <= 1, "{x} {y}: {c:?} {want:?}");
            }
        }
    }

    /// The strip across the top of the window has only a lower edge.
    #[test]
    fn a_strip_ends_with_the_window() {
        let p = Pane {
            x: 0.0,
            y: 0.0,
            width: WIDTH as f32,
            height: 90.0,
            radius: 0.0,
            kind: Kind::Strip,
            ..parse(REQUEST).unwrap()
        };
        let d = draw(&page(Some(0..20), 0), WIDTH, &p).unwrap();
        assert_eq!(pixel(&d, 0, 0)[3], 255);
        // no line of light, and the same at the window's side as further in
        let plain = draw(&page(None, 0), WIDTH, &p).unwrap();
        assert_eq!(pixel(&plain, 0, 20), pixel(&plain, 160, 20));
        assert_eq!(pixel(&plain, 160, 0), pixel(&plain, 160, 30));
    }
}
