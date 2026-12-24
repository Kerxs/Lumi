//! 液态玻璃 (`Theme.glass`): what floats over the pages (the title bar, dialogs, lists, notices) is a thick
//! pane of glass. What passes under it is softened a little, bent at its round edge and parted into its
//! colours there; nothing is painted on the edge. Cards and the background stay as they are. The
//! renderer does it (`rust/patches`: Slint's `backdrop-blur` plus a lens made from the one of Backdrop,
//! github.com/Kyant0/AndroidLiquidGlass). The same sizes as in the Android app (Glass.kt). From macOS 26 on
//! the topmost pane is the system's own glass (`macglass.rs`).

use crate::app::App;
use crate::{prefs, Ctl, Theme};
use i_slint_renderer_femtovg::glass::{self, Style};
use slint::ComponentHandle;

/// The edge of the panes, by level.
fn lens(level: i32, dark: bool) -> Option<Style> {
    let (band, bend, spread) = match level {
        1 => (24.0, 60.0, 0.18),
        2 => (34.0, 100.0, 0.30),
        _ => return None,
    };
    Some(Style {
        band,
        bend,
        spread,
        // `Theme.dim`
        dim: if dark { 96.0 } else { 31.0 } / 255.0,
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
    glass::set_style(lens(level, dark));
    #[cfg(target_os = "macos")]
    {
        crate::macglass::host(crate::hwnd(a), level, dark);
        c.set_glass_native(crate::macglass::available());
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
        assert_eq!(lens(0, true), None);
    }

    /// Both levels bend and part the light, the second one more; a rim wider than it bends would
    /// show parts of the page twice.
    #[test]
    fn both_levels_bend_and_part() {
        let (a, b) = (lens(1, true).unwrap(), lens(2, true).unwrap());
        assert!(a.bend >= a.band && a.spread > 0.0);
        assert!(b.band > a.band && b.bend > a.bend && b.spread > a.spread);
        assert!(lens(1, false).unwrap().dim < a.dim, "a light window is hardly dimmed");
    }
}
