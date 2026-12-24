//! 液态玻璃 as a picture, for the system whose own interface cannot bend what lies under a pane
//! (HarmonyOS): from a picture of what is under it, the pane as the other apps draw it. The same shapes
//! and numbers as LENS of the Android app (Glass.kt), which is made from Backdrop's lens
//! (github.com/Kyant0/AndroidLiquidGlass, Copyright 2025 Kyant, Apache License 2.0).

use serde_json::Value;

/// As in Glass.kt: the edge's width, from how far inside it shows things and how far it parts their
/// colours, how soft they are (dp), and how much of the pane's own colour lies over them.
struct Level {
    band: f32,
    bend: f32,
    split: f32,
    soft: f32,
    tint: f32,
}

const LEVELS: [Level; 2] = [
    Level {
        band: 24.0,
        bend: 60.0,
        split: 0.18,
        soft: 2.9,
        tint: 0.36,
    },
    Level {
        band: 34.0,
        bend: 100.0,
        split: 0.30,
        soft: 1.7,
        tint: 0.22,
    },
];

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
    page.soften(level.soft * pane.unit);

    let unit = pane.unit;
    let short = pane.width.min(pane.height) / 2.0;
    let beyond = if pane.kind == Kind::Strip { 40.0 * unit } else { 0.0 };
    let size = [pane.width + 2.0 * beyond, pane.height + beyond];
    let half = [size[0] / 2.0, size[1] / 2.0];
    let radius = pane.radius.min(short).max(unit);
    let band = (level.band * unit).min(short * 0.84);
    let bend = (level.bend * unit).min(short * 2.1);
    let own = level.tint
        + match pane.kind {
            Kind::Bar => 0.0,
            // dark words on a light pane are lost sooner over something dark
            _ if pane.tint & 255 > 128 => 0.2,
            _ => 0.08,
        };
    let tint = [16, 8, 0].map(|s| ((pane.tint >> s) & 255) as f32 / 255.0);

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
            let see = |by: f32| page.at(pane.x + at[0] - way[0] * by - 0.5, pane.y + at[1] - way[1] * by - 0.5);
            let mut c = if depth >= band {
                see(0.0)
            } else {
                // a quarter circle: flat inside, steep at the very edge
                let t = 1.0 - depth.max(0.0) / band;
                let by = (1.0 - (1.0 - t * t).max(0.0).sqrt()) * bend;
                let mut sum = [0.0f32; 3];
                for (k, tone) in spectrum {
                    let seen = see(by * (1.0 + level.split * k));
                    (0..3).for_each(|i| sum[i] += seen[i] * tone[i]);
                }
                sum
            };
            (0..3).for_each(|i| c[i] += (tint[i] - c[i]) * own);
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

    /// Nothing under it but one colour: nothing is bent, the middle is that colour and the pane's own.
    #[test]
    fn a_plain_background_takes_no_part() {
        let mut p = parse(REQUEST).unwrap();
        for (kind, tint, own) in [(Kind::Bar, 0x1C, 0.22), (Kind::Dialog, 0x1C, 0.30), (Kind::Dialog, 0xFF, 0.42)] {
            p.kind = kind;
            p.tint = tint * 0x10101;
            let d = draw(&page(None, 0x60), WIDTH, &p).unwrap();
            assert_eq!((d.0, d.1, d.2.len()), (300, 100, 300 * 100 * 4));
            assert_eq!(pixel(&d, 0, 0), [0; 4], "round corners");
            let want = 0x60 as f32 + (tint as f32 - 0x60 as f32) * own;
            let mid = pixel(&d, 150, 50);
            assert!((mid[0] as f32 - want).abs() <= 1.0 && mid[0] == mid[2], "{mid:?} {want}");
        }
    }

    /// A white bar beside the edge is seen again in the edge, blue on another place than red.
    #[test]
    fn the_edge_bends_and_parts_what_is_under_it() {
        let mut p = parse(REQUEST).unwrap();
        (p.radius, p.level) = (10.0, 2);
        let d = draw(&page(Some(60..75), 0), WIDTH, &p).unwrap();
        let row: Vec<[u8; 4]> = (0..40).map(|x| pixel(&d, x, 60)).collect();
        let seen = row.iter().filter(|c| c[1] > 90).count();
        let parted = row.iter().filter(|c| c[0].abs_diff(c[2]) > 30).count();
        assert!(seen >= 4 && parted >= 8, "{seen} {parted} {row:?}");
        // where the pane is flat it is where it is
        assert!(pixel(&d, 57, 50)[1] > 120 && pixel(&d, 120, 50)[1] < 40);
    }

    /// Where a round corner begins the straight edge still bends straight inward: stripes that run
    /// across the edge stay whole. One line of pixels there was bent aslant.
    #[test]
    fn no_line_where_the_corners_begin() {
        let mut p = parse(REQUEST).unwrap();
        (p.width, p.height, p.radius, p.level) = (301.0, 101.0, 20.5, 2);
        // darker from top to bottom, the same from left to right
        let under: Vec<u8> = (0..WIDTH * HEIGHT)
            .flat_map(|i| [(i / WIDTH * 2) as u8; 3].into_iter().chain([255]))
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
        assert!(pixel(&d, 3, 20)[1] > 140 && pixel(&d, 60, 20)[1] < 40, "not bent at the side");
    }
}
