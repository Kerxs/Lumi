//! 液态玻璃 (`Theme.glass`): what floats over the pages (the title bar, dialogs, lists, notices) is a thick
//! pane of glass. In its middle what passes under it is only a soft light, so that words can be read there;
//! at its round edge it is sharp, bent and parted into its colours. Nothing is painted on the edge, and over
//! a plain ground edge and middle are alike. Cards and the background stay as they are. The renderer does it
//! (`rust/patches`: Slint's `backdrop-blur` plus a lens made from the one of Backdrop,
//! github.com/Kyant0/AndroidLiquidGlass). The same sizes as in the Android app (Glass.kt). From macOS 26 on
//! the topmost pane is the system's own glass (`macglass.rs`).

use crate::app::App;
use crate::{prefs, Ctl, Theme};
use i_slint_renderer_femtovg::glass::{self, Shape, Style};
use slint::ComponentHandle;

/// The panes, by level. The same numbers as in glasspane.rs and Glass.kt.
fn style(level: i32, dark: bool, black: bool) -> Option<Style> {
    // dark words on a light pane are lost sooner over something dark
    let more = if dark { 0.0 } else { 0.1 };
    let shape = |band: f32, bend: f32, own: f32| Shape {
        band,
        bend,
        own: own + more,
    };
    let tint = match (dark, black) {
        (false, _) => 1.0,
        // a little lighter than the cards, so that the pane can be seen where nothing passes under it
        (true, false) => 48.0 / 255.0,
        (true, true) => 37.0 / 255.0,
    };
    let common = Style {
        strip: shape(18.0, 34.0, 0.52),
        dialog: shape(24.0, 44.0, 0.60),
        spread: 0.36,
        frost: 10.0,
        tint,
        keep: 0.9,
        lively: 1.5,
        // `Theme.dim`
        dim: if dark { 96.0 } else { 31.0 } / 255.0,
    };
    match level {
        1 => Some(Style {
            strip: shape(16.0, 28.0, 0.62),
            dialog: shape(20.0, 34.0, 0.70),
            spread: 0.30,
            frost: 12.0,
            keep: 0.8,
            ..common
        }),
        2 => Some(common),
        _ => None,
    }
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
    glass::set_style(style(level, dark, t.get_black()));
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
        assert_eq!(style(0, true, false), None);
    }

    /// Both levels bend and part the light, the second one more and with a clearer middle.
    #[test]
    fn both_levels_bend_and_part() {
        let (a, b) = (style(1, true, false).unwrap(), style(2, true, false).unwrap());
        for (a, b) in [(a.strip, b.strip), (a.dialog, b.dialog)] {
            assert!(a.bend >= a.band && b.band > a.band && b.bend > a.bend && b.own < a.own);
        }
        assert!(a.spread > 0.0 && b.spread > a.spread && b.frost < a.frost && b.keep > a.keep);
        let light = style(1, false, false).unwrap();
        assert!(light.dim < a.dim, "a light window is hardly dimmed");
        assert!(light.dialog.own > a.dialog.own && light.dialog.own < 1.0);
    }
}
