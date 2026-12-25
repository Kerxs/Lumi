//! 外观: light or dark, 纯黑 and 主题配色 as the preferences say, for every window (the main one, the
//! installer, the uninstaller, the 屏幕读题 panel).

use crate::{prefs, Shades, Theme};
use xxt_core::palette;

/// system | light | dark. Dark unless the user picked another.
pub fn mode() -> String {
    let mode = prefs::get_or("ui/theme", "dark");
    if ["system", "light"].contains(&mode.as_str()) {
        mode
    } else {
        "dark".into()
    }
}

/// The picked colour as `#RRGGBB`; "" is 黑白.
pub fn accent() -> String {
    palette::parse(&prefs::get_or("ui/accent", ""))
        .map(palette::hex)
        .unwrap_or_default()
}

pub fn color(c: palette::Rgb) -> slint::Color {
    slint::Color::from_argb_encoded(0xFF00_0000 | c)
}

pub fn shades(accent: &str, dark: bool) -> Shades {
    let s = palette::shades(palette::parse(accent), dark);
    Shades {
        accent: color(s.accent),
        hover: color(s.hover),
        pressed: color(s.pressed),
        text: color(s.text),
        soft: color(s.soft),
    }
}

pub fn apply(t: &Theme) {
    t.set_dark(match mode().as_str() {
        "light" => false,
        "system" => prefs::system_dark(),
        _ => true,
    });
    t.set_black(prefs::get_bool("ui/black", false));
    let accent = accent();
    t.set_light_shades(shades(&accent, false));
    t.set_dark_shades(shades(&accent, true));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 黑白 comes out exactly as it is written in theme.slint.
    #[test]
    fn no_colour_is_black_and_white() {
        assert_eq!(shades("", true).accent, slint::Color::from_rgb_u8(0xF5, 0xF5, 0xF5));
        assert_eq!(shades("", false).text, slint::Color::from_rgb_u8(0xFF, 0xFF, 0xFF));
        assert_eq!(shades("乱写", false).accent, slint::Color::from_rgb_u8(0x11, 0x11, 0x11));
    }

    /// Slint's own widgets bring their own look: scroll bars with arrows that do nothing here, other colours.
    #[test]
    fn the_interface_uses_no_ready_made_widgets() {
        let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let mut seen = 0;
        for file in std::fs::read_dir(ui).unwrap().flatten() {
            let path = file.path();
            if path.extension().is_some_and(|e| e == "slint") {
                seen += 1;
                assert!(
                    !std::fs::read_to_string(&path).unwrap().contains("std-widgets"),
                    "{}",
                    path.display()
                );
            }
        }
        assert!(seen > 5);
    }

    /// The icons in a text: written out, or as `\u{…}`.
    fn icons(text: &str) -> Vec<char> {
        let escaped = text
            .split("\\u{")
            .skip(1)
            .filter_map(|s| u32::from_str_radix(s.split('}').next()?, 16).ok())
            .filter_map(char::from_u32);
        text.chars()
            .chain(escaped)
            .filter(|c| ('\u{E000}'..='\u{F8FF}').contains(c))
            .collect()
    }

    /// Windows has a font with all of them; Linux and macOS get this one, and what it lacks is an empty
    /// place there (assets/make_linux_icons.py).
    #[test]
    fn every_icon_is_in_the_built_in_font() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let font = std::fs::read(here.join("ui/assets/lumi-icons.ttf")).unwrap();
        let font = ttf_parser::Face::parse(&font, 0).unwrap();
        let mut files = vec![here.join("../xxt-core/resource/schema.json")];
        for folder in ["ui", "src"] {
            files.extend(std::fs::read_dir(here.join(folder)).unwrap().flatten().map(|f| f.path()));
        }
        let mut seen = std::collections::HashSet::new();
        // this file names the first and the last place for icons
        for path in files.iter().filter(|p| p.is_file() && !p.ends_with("look.rs")) {
            for icon in icons(&std::fs::read_to_string(path).unwrap()) {
                assert!(font.glyph_index(icon).is_some(), "{icon:?} of {}", path.display());
                seen.insert(icon);
            }
        }
        assert!(seen.len() > 40, "{}", seen.len());
    }

    /// A font that macOS does not have would show the interface there in a mix of others, without bold.
    #[test]
    fn the_font_of_the_interface_comes_with_macos() {
        let theme = include_str!("../ui/theme.slint");
        let (_, rest) = theme.split_once("ui-font: root.mac ? \"").unwrap();
        let font = rest.split('"').next().unwrap();
        assert_eq!(font, "Hiragino Sans GB");
        #[cfg(target_os = "macos")]
        assert!(std::path::Path::new("/System/Library/Fonts").join(format!("{font}.ttc")).is_file());
    }
}
