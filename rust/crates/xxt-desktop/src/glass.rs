//! 液态玻璃 (`Theme.glass`): the bar with the tabs that floats over the pages is a thick pane of clear glass, and the
//! mark in it becomes a drop of glass when it is held or moved. Everything else (buttons, dialogs, the title bar,
//! cards) is flat: the user wants it nowhere else. The renderer does it (`rust/patches`: Slint's `backdrop-blur`
//! plus a lens made from the one of Backdrop, github.com/Kyant0/AndroidLiquidGlass). The same sizes as in the
//! Android app (Glass.kt). From macOS 26 on the bar is the system's own glass (`macglass.rs`).

use crate::app::App;
use crate::{prefs, Ctl, Theme};
use i_slint_renderer_femtovg::glass::{self, Style};
use slint::ComponentHandle;

/// The bar, by level: what goes on under it stays sharp, a grey (in the light look white) lies over it.
fn style(level: i32, dark: bool) -> Option<Style> {
    Some(Style {
        band: 14.0,
        bend: 22.0,
        spread: 0.4,
        soft: 0.8,
        tint: if dark { 0.21 } else { 1.0 },
        own: match level {
            1 => 0.72,
            2 => 0.6,
            _ => return None,
        },
        keep: 0.9,
    })
}

/// The preference: `none` (also for anything unknown), `standard` or `ultra`.
pub fn mode(value: &str) -> &'static str {
    match value {
        "standard" => "standard",
        "ultra" => "ultra",
        _ => "none",
    }
}

fn level(mode: &str) -> i32 {
    match mode {
        "standard" => 1,
        "ultra" => 2,
        _ => 0,
    }
}

/// Brings the window to the preference. Without a graphics card there is no glass at all, which the
/// settings page says.
pub fn apply(a: &App) {
    let c = a.w.global::<Ctl>();
    let t = a.w.global::<Theme>();
    let mode = mode(&prefs::get_or("ui/glass", "none"));
    let ready = glass::ready();
    let level = level(mode);
    let dark = t.get_dark();
    glass::set_style(style(level, dark));
    #[cfg(target_os = "macos")]
    {
        crate::macglass::host(crate::hwnd(a), level, dark);
        c.set_glass_native(crate::macglass::available());
        t.set_glass_native(crate::macglass::available());
    }
    c.set_glass(mode.into());
    c.set_glass_failed(level != 0 && !ready);
    t.set_glass(if ready { level } else { 0 });
    a.w.window().request_redraw();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_three_levels_and_none_by_default() {
        assert_eq!(mode(""), "none");
        assert_eq!(mode("乱写"), "none");
        assert_eq!(level(mode("none")), 0);
        for (name, n) in [("standard", 1), ("ultra", 2)] {
            assert_eq!(level(mode(name)), n);
        }
        assert_eq!(style(0, true), None);
    }

    /// The first level shows less of the page than the second.
    #[test]
    fn levels_differ_in_how_much_lies_over_the_page() {
        for dark in [true, false] {
            assert!(style(1, dark).unwrap().own > style(2, dark).unwrap().own);
        }
    }
}
