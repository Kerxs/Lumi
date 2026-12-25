//! 液态玻璃 as a picture, for the system whose own interface cannot bend what lies under a pane
//! (HarmonyOS, iOS before 26): from a picture of what is under it, the pane as the other apps draw it. The
//! same shapes and numbers as Glass.kt of the Android app, which is made from Backdrop's lens
//! (github.com/Kyant0/AndroidLiquidGlass, Copyright 2025 Kyant, Apache License 2.0).

use serde_json::Value;

/// The edge's width, from how far inside it shows things (dp), and how much of the pane's own colour lies
/// over its middle.
struct Edge {
    band: f32,
    bend: f32,
    own: f32,
}

/// As in Glass.kt. `split`: how far the edge parts the colours; `soft` and `frost`: how soft it and the
/// middle show things (standard deviations in dp); `keep`: how strongly the edge shows them.
struct Level {
    bar: Edge,
    strip: Edge,
    dialog: Edge,
    split: f32,
    soft: f32,
    frost: f32,
    keep: f32,
}

const fn edge(band: f32, bend: f32, own: f32) -> Edge {
    Edge { band, bend, own }
}

const LEVELS: [Level; 2] = [
    Level {
        bar: edge(16.0, 28.0, 0.56),
        strip: edge(16.0, 28.0, 0.62),
        dialog: edge(20.0, 34.0, 0.70),
        split: 0.30,
        soft: 1.4,
        frost: 12.0,
        keep: 0.8,
    },
    Level {
        bar: edge(18.0, 34.0, 0.46),
        strip: edge(18.0, 34.0, 0.52),
        dialog: edge(24.0, 44.0, 0.60),
        split: 0.36,
        soft: 1.1,
        frost: 10.0,
        keep: 0.9,
    },
];

/// The saturation of the light in the middle.
const LIVELY: f32 = 1.5;
/// How much more of the pane's own colour lies over light that is far from it, like white under a dark pane:
/// it would swallow the words there.
const FIRM: f32 = 0.75;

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
    /// Its own colour, 0xRRGGBB.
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
    let level = LEVELS.get(pane.level.checked_sub(1)?)?;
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
    // the middle is so soft that a picture of a quarter of the size will do
    let coarse = ((level.frost * pane.unit / 3.0) as usize).clamp(1, 4);
    let mut frost = page.smaller(coarse);
    frost.soften(level.frost * pane.unit / coarse as f32);
    page.soften(level.soft * pane.unit);

    let unit = pane.unit;
    let short = pane.width.min(pane.height) / 2.0;
    let beyond = if pane.kind == Kind::Strip { 40.0 * unit } else { 0.0 };
    let size = [pane.width + 2.0 * beyond, pane.height + beyond];
    let half = [size[0] / 2.0, size[1] / 2.0];
    let radius = pane.radius.min(short).max(unit);
    let edge = match pane.kind {
        Kind::Bar => &level.bar,
        Kind::Strip => &level.strip,
        Kind::Dialog => &level.dialog,
    };
    let band = (edge.band * unit).min(short * 0.84);
    let bend = (edge.bend * unit).min(short * 2.1);
    // dark words on a light pane are lost sooner over something dark
    let own = edge.own + if pane.tint & 255 > 128 { 0.1 } else { 0.0 };
    let tint = [16, 8, 0].map(|s| ((pane.tint >> s) & 255) as f32 / 255.0);
    let mixed = |v: f32, c: usize, own: f32| v + (tint[c] - v) * own;
    // what the edge shows of a place: never more than the same light in the middle, so that over a plain
    // ground the two are alike
    let shown = |v: f32, c: usize| (v * level.keep).min(mixed(v, c, own));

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
            let far = grey - tint[1];
            let firm = own + (1.0 - own) * FIRM * (1.0 - rim) * far * far;
            let mut c = [0, 1, 2].map(|i| mixed((grey + (light[i] - grey) * LIVELY).clamp(0.0, 1.0), i, firm));
            if depth < band {
                // a quarter circle: flat inside, steep at the very edge
                let t = 1.0 - depth.max(0.0) / band;
                let by = (1.0 - (1.0 - t * t).max(0.0).sqrt()) * bend;
                let mut sum = [0.0f32; 3];
                for (k, tone) in spectrum {
                    let by = by * (1.0 + level.split * k);
                    let seen = page.at(place[0] - way[0] * by - 0.5, place[1] - way[1] * by - 0.5);
                    (0..3).for_each(|i| sum[i] += seen[i] * tone[i]);
                }
                (0..3).for_each(|i| c[i] = (c[i] - rim * shown(light[i], i)).max(0.0) + rim * shown(sum[i], i));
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

    /// Nothing under it but one colour, dark or bright: that colour and the pane's own, and no frame, the edge
    /// is as the middle.
    #[test]
    fn a_plain_background_takes_no_part() {
        let mut p = parse(REQUEST).unwrap();
        // the page and the cards of each look
        let (dark, light) = ([0x00, 0x11, 0x1C], [0xF5, 0xFA, 0xFF]);
        for (kind, tint, own, grounds) in [
            (Kind::Bar, 0x30, 0.46, dark),
            (Kind::Dialog, 0x30, 0.60, dark),
            (Kind::Bar, 0xFF, 0.56, light),
            (Kind::Dialog, 0xFF, 0.70, light),
        ] {
            for under in grounds {
                p.kind = kind;
                p.tint = tint * 0x10101;
                let d = draw(&page(None, under), WIDTH, &p).unwrap();
                assert_eq!((d.0, d.1, d.2.len()), (300, 100, 300 * 100 * 4));
                assert_eq!(pixel(&d, 0, 0), [0; 4], "round corners");
                let want = under as f32 + (tint as f32 - under as f32) * own;
                for (x, y) in [(150, 50), (150, 1), (150, 9), (2, 50), (14, 50)] {
                    let c = pixel(&d, x, y);
                    assert!((c[0] as f32 - want).abs() <= 1.0 && c[0] == c[2], "{x} {y}: {c:?} {want}");
                }
            }
        }
    }

    /// White under a dark pane, black under a light one: words can still be read in the middle, and the edge
    /// shows it all the same.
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
                let (middle, edge) = (pixel(&d, 150, 50)[1], pixel(&d, 150, 1)[1]);
                let contrast = crate::palette::contrast(words, u32::from(middle) * 0x10101);
                assert!(contrast >= 2.4, "{kind:?} {level} {tint:x}: {middle} {contrast}");
                assert!(middle.abs_diff(tint as u8) + 8 < edge.abs_diff(tint as u8), "{middle} {edge}");
            }
        }
    }

    /// Fine stripes under the middle of a dialog are gone, words can be read on it; its edge still shows them.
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
            assert!(range(50) <= 6 && range(2) > 30, "{level}: {} {}", range(50), range(2));
        }
    }

    /// A white bar further inside is seen again in the edge, blue on another place than red; where the pane is
    /// flat there is only its light, where it is.
    #[test]
    fn the_edge_bends_and_parts_what_is_under_it() {
        let mut p = parse(REQUEST).unwrap();
        (p.radius, p.level) = (10.0, 2);
        let d = draw(&page(Some(35..50), 0), WIDTH, &p).unwrap();
        let row: Vec<[u8; 4]> = (0..12).map(|x| pixel(&d, x, 50)).collect();
        let seen = row.iter().filter(|c| c[1] > 90).count();
        let parted = row.iter().filter(|c| c[0].abs_diff(c[2]) > 30).count();
        assert!(seen >= 2 && parted >= 3, "{seen} {parted} {row:?}");
        assert!(row[8][1] < 40, "nothing between the two: {row:?}");
        assert!(pixel(&d, 32, 50)[1] > 45 && pixel(&d, 120, 50)[1] < 15);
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
            for x in 0..d.0 {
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
        assert!(pixel(&d, 3, 20)[1] > 70 && pixel(&d, 60, 20)[1] < 40, "not bent at the side");
    }
}
