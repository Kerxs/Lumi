//! 液态玻璃 (`Theme.glass`): what floats over the pages (the bar with the tabs, the title bar, dialogs, lists,
//! notices) is a thick pane of glass. The two bars are clear; in the middle of the others what passes under it is only a soft light, so that words can be read there;
//! at its round edge it is sharp, bent and parted into its colours. Nothing is painted on the edge, and over
//! a plain ground edge and middle are alike. Cards and the background stay as they are. The renderer does it
//! (`rust/patches`: Slint's `backdrop-blur` plus a lens made from the one of Backdrop,
//! github.com/Kyant0/AndroidLiquidGlass). The same sizes as in the Android app (Glass.kt). From macOS 26 on
//! the topmost pane is the system's own glass (`macglass.rs`). As long as 底板也用液态玻璃 is off (as it is at
//! first) these grounds are solid and only what is pressed is of glass.

use crate::app::App;
use crate::{prefs, Ctl, Theme};
use i_slint_renderer_femtovg::glass::{self, Clear, Shape, Style};
use slint::ComponentHandle;

/// The panes, by level: one recipe measured on a phone's control centre, the same in glasspane.rs and Glass.kt.
/// Frosted up to the very edge (`Theme.blur-over`), a little white over it, light bent a little and hardly parted.
fn style(level: i32, dark: bool) -> Option<Style> {
    // dark words need more white under them than white ones take
    let own = match (level, dark) {
        (1, true) => 0.28,
        (2, true) => 0.20,
        (1, false) => 0.68,
        (2, false) => 0.62,
        _ => return None,
    };
    let shape = Shape {
        band: 14.0,
        bend: 22.0,
        own,
    };
    Some(Style {
        strip: shape,
        // the bar of the Android app: what goes on under it stays sharp, its edge parts the colours a little
        clear: Clear {
            soft: 0.8,
            tint: if dark { 0.21 } else { 1.0 },
            own: if level == 1 { 0.72 } else { 0.6 },
            spread: 0.4,
        },
        dialog: shape,
        spread: 0.1,
        frost: 16.0,
        tint: 1.0,
        keep: 0.9,
        lively: 1.9,
        // bright light would swallow white words
        calm: if dark { 0.92 } else { 0.0 },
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
    // the grounds of what floats: only when the user wants them of glass too
    let grounds = prefs::get_bool("ui/glassPanes", false);
    // buttons have their lens in any case; a ground is a pane when it asks for a blur (`Theme.blur-over`)
    glass::set_style(style(level, dark));
    #[cfg(target_os = "macos")]
    {
        crate::macglass::host(crate::hwnd(a), if grounds { level } else { 0 }, dark);
        c.set_glass_native(crate::macglass::available());
        t.set_glass_native(crate::macglass::available());
    }
    c.set_glass(mode.into());
    c.set_glass_panes(grounds);
    t.set_glass_panes(grounds);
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

    /// The first level is milkier than the second, and light panes have more white for their dark words.
    #[test]
    fn levels_differ_in_how_much_white_they_have() {
        let own = |level, dark| style(level, dark).unwrap().dialog.own;
        assert!(own(1, true) > own(2, true) && own(1, false) > own(2, false) && own(2, false) > own(1, true));
        assert!(
            style(1, false).unwrap().dim < style(1, true).unwrap().dim,
            "a light window is hardly dimmed"
        );
    }
}
