//! 主题配色: from the one colour the user picked, the shades each app's theme needs, for the light and
//! the dark look. One place for all platforms, so that the same colour looks the same everywhere and
//! text on it (and in it) can always be read. No colour picked: black and white, like the icon.

use serde_json::{json, Value};

/// 0xRRGGBB.
pub type Rgb = u32;

/// What the picker offers besides 黑白 ("").
pub const PRESETS: [(&str, &str); 8] = [
    ("黑白", ""),
    ("蓝", "#3B82F6"),
    ("靛", "#6366F1"),
    ("紫", "#A855F7"),
    ("粉", "#EC4899"),
    ("橙", "#F97316"),
    ("绿", "#22C55E"),
    ("青", "#14B8A6"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shades {
    pub accent: Rgb,
    pub hover: Rgb,
    pub pressed: Rgb,
    /// Text and icons on `accent`.
    pub text: Rgb,
    /// A quiet background for text in `accent`.
    pub soft: Rgb,
}

const LIGHT: Shades = Shades {
    accent: 0x111111,
    hover: 0x2A2A2A,
    pressed: 0x000000,
    text: 0xFFFFFF,
    soft: 0xEBEBEB,
};
const DARK: Shades = Shades {
    accent: 0xF5F5F5,
    hover: 0xFFFFFF,
    pressed: 0xD9D9D9,
    text: 0x111111,
    soft: 0x2C2C2C,
};

/// `#3B82F6`, `3b82f6` or `#38f`.
pub fn parse(text: &str) -> Option<Rgb> {
    let t = text.trim();
    let t = t.strip_prefix(['#', '＃']).unwrap_or(t);
    if !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(t, 16).ok()?;
    match t.len() {
        6 => Some(v),
        3 => Some([v >> 8, (v >> 4) & 15, v & 15].iter().fold(0, |all, d| (all << 8) | (d * 17))),
        _ => None,
    }
}

pub fn hex(c: Rgb) -> String {
    format!("#{c:06X}")
}

fn parts(c: Rgb) -> [f32; 3] {
    [16, 8, 0].map(|s| ((c >> s) & 255) as f32)
}

fn join(p: [f32; 3]) -> Rgb {
    p.iter().fold(0, |all, v| (all << 8) | v.round().clamp(0.0, 255.0) as u32)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let (a, b) = (parts(a), parts(b));
    join([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t))
}

/// WCAG 2 contrast: 1 (the same) to 21 (black and white).
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let light = |c: Rgb| {
        let [r, g, b] = parts(c).map(|v| {
            let v = v / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (light(a) + 0.05, light(b) + 0.05);
    a.max(b) / a.min(b)
}

/// The colour is moved towards white (dark look) or black (light look) until it reads as text on the
/// cards and on its own quiet background.
pub fn shades(color: Option<Rgb>, dark: bool) -> Shades {
    let Some(color) = color else {
        return if dark { DARK } else { LIGHT };
    };
    let (surface, away, soft) = if dark {
        (0x1C1C1C, 0xFFFFFF, 0.16)
    } else {
        (0xFFFFFF, 0x000000, 0.1)
    };
    let (accent, soft) = (0..=50)
        .map(|step| {
            let accent = mix(color, away, step as f32 / 50.0);
            (accent, mix(surface, accent, soft))
        })
        .find(|&(accent, soft)| contrast(accent, surface) >= 4.5 && contrast(accent, soft) >= 4.5)
        .unwrap_or((away, surface));
    Shades {
        accent,
        hover: mix(accent, 0xFFFFFF, 0.14),
        pressed: mix(accent, 0x000000, 0.14),
        text: if dark { DARK.text } else { LIGHT.text },
        soft,
    }
}

/// The colour at this place (0 to 360) of the picker's rainbow.
pub fn from_hue(degrees: f32) -> Rgb {
    // hue, saturation 85 %, lightness 60 %: the presets are about as strong
    let (s, l) = (0.85_f32, 0.6_f32);
    let a = s * l.min(1.0 - l);
    join([0.0, 8.0, 4.0].map(|n: f32| {
        let k = (n + degrees.rem_euclid(360.0) / 30.0) % 12.0;
        255.0 * (l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0))
    }))
}

/// Where a colour is on the rainbow; None for a grey.
pub fn hue_of(c: Rgb) -> Option<f32> {
    let [r, g, b] = parts(c);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    if d < 1.0 {
        return None;
    }
    let h = if max == r {
        (g - b) / d
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    Some((h * 60.0).rem_euclid(360.0))
}

/// How a picked colour is called.
pub fn name(color: Option<Rgb>) -> String {
    let code = color.map(hex).unwrap_or_default();
    PRESETS.iter().find(|(_, c)| *c == code).map_or(code, |(name, _)| (*name).into())
}

/// For the phone apps, everything in one call. `text` is what the user typed or picked, or `hue=210`.
/// "" is 黑白 (valid); what is no colour is not valid and gives 黑白 too.
/// `{"valid", "color", "name", "hue", "light": {"accent", "pressed", "text", "soft"}, "dark": {…},
/// "presets": [{"name", "color"}]}`
pub fn theme(text: &str) -> Value {
    let color = match text.strip_prefix("hue=").and_then(|h| h.parse().ok()) {
        Some(degrees) => Some(from_hue(degrees)),
        None => parse(text),
    };
    let look = |dark| {
        let s = shades(color, dark);
        json!({"accent": hex(s.accent), "pressed": hex(s.pressed), "text": hex(s.text), "soft": hex(s.soft)})
    };
    json!({
        "valid": color.is_some() || text.trim().is_empty(),
        "color": color.map(hex).unwrap_or_default(),
        "name": name(color),
        "hue": color.and_then(hue_of).unwrap_or(0.0).round(),
        "light": look(false),
        "dark": look(true),
        "presets": PRESETS.iter().map(|(name, color)| json!({"name": name, "color": color})).collect::<Value>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_read_as_people_write_it() {
        for t in ["#3B82F6", "3b82f6", " #3b82f6 ", "＃3B82F6"] {
            assert_eq!(parse(t), Some(0x3B82F6), "{t}");
        }
        assert_eq!(parse("#38f"), Some(0x3388FF));
        for t in ["", "#", "蓝", "#12345", "#1234567", "+12345", "#12 456"] {
            assert_eq!(parse(t), None, "{t}");
        }
        assert_eq!(hex(0x0000FF), "#0000FF");
    }

    /// Text in the colour, text on it, and text on its quiet background: always readable (WCAG AA).
    #[test]
    fn every_colour_can_be_read() {
        let mut colors: Vec<Rgb> = (0..360).step_by(5).map(|h| from_hue(h as f32)).collect();
        colors.extend(PRESETS.iter().filter_map(|(_, c)| parse(c)));
        colors.extend([
            0x000000, 0xFFFFFF, 0x808080, 0xFFFF00, 0x0000FF, 0x000080, 0x00FF00, 0xFF0000, 0x1C1C1C,
        ]);
        for c in colors {
            for (dark, surface) in [(false, 0xFFFFFF), (true, 0x1C1C1C)] {
                let s = shades(Some(c), dark);
                assert!(contrast(s.accent, surface) >= 4.5, "{c:06X} {dark} {s:X?}");
                assert!(contrast(s.accent, s.soft) >= 4.5, "{c:06X} {dark} {s:X?}");
                for back in [s.accent, s.hover, s.pressed] {
                    assert!(contrast(s.text, back) >= 3.8, "{c:06X} {dark} {s:X?}");
                }
                assert!(contrast(s.text, s.accent) >= 4.5, "{c:06X} {dark} {s:X?}");
            }
        }
    }

    #[test]
    fn a_colour_that_reads_well_stays_as_it_is() {
        assert_eq!(shades(Some(0xF97316), true).accent, 0xF97316);
        assert_eq!(shades(Some(0x1D4ED8), false).accent, 0x1D4ED8);
    }

    #[test]
    fn the_rainbow_goes_there_and_back() {
        for h in (0..360).step_by(15) {
            let back = hue_of(from_hue(h as f32)).unwrap();
            assert!((back - h as f32).abs() < 1.5, "{h} {back}");
        }
        assert_eq!(hue_of(0x808080), None);
        assert_eq!(from_hue(360.0), from_hue(0.0));
    }

    /// 黑白 is written in each app's theme, for the time before the core is asked.
    #[test]
    fn black_and_white_is_the_same_in_every_app() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
        for (file, prefix) in [
            ("rust/crates/xxt-desktop/ui/theme.slint", "#"),
            ("android/app/src/main/java/io/github/kerxs/xxtplus/Theme.kt", "0xFF"),
            ("ios/Lumi/Theme.swift", "0x"),
            ("harmony/entry/src/main/ets/ui/Theme.ets", "#"),
        ] {
            let text = std::fs::read_to_string(format!("{root}/{file}")).unwrap().to_uppercase();
            for s in [LIGHT, DARK] {
                for c in [s.accent, s.text, s.soft] {
                    assert!(text.contains(&format!("{}{c:06X}", prefix.to_uppercase())), "{file} {c:06X}");
                }
            }
        }
        assert_eq!(theme("")["dark"]["accent"], "#F5F5F5");
        assert_eq!(theme("")["valid"], true);
        assert_eq!(theme("不是颜色")["valid"], false);
        assert_eq!(theme("38f")["color"], "#3388FF");
        assert_eq!(theme("38f")["name"], "#3388FF");
        assert_eq!(theme("#3b82f6")["name"], "蓝");
        assert_eq!(theme("hue=0")["color"], hex(from_hue(0.0)).as_str());
        assert_eq!(theme("hue=NaN")["valid"], true);
        assert_eq!(theme("")["presets"][1]["color"], "#3B82F6");
    }
}
