//! Window size that fits the screen (no saved size: a share of the work area; a saved size from a
//! bigger monitor or scale is shrunk to fit). All sizes are logical pixels.

/// Smallest window the layout still fits in (ui/app.slint `min-width` / `min-height`).
pub const MIN: (f32, f32) = (820.0, 600.0);
/// The size used when the screen is unknown.
pub const DEFAULT: (f32, f32) = (1100.0, 720.0);
/// A first start: a share of the screen that leaves the desktop in sight all round, on a small screen
/// enough for the pages, on a big one no more than they can use.
const SHARE: (f32, f32) = (0.64, 0.7);
const ENOUGH: (f32, f32) = (960.0, 640.0);
const MAX_FIRST: (f32, f32) = (1280.0, 820.0);
/// Never more of the screen than this, unless the user made it so.
const MOST: f32 = 0.9;

/// `saved`: the size kept from last time (None on first start); `work`: the screen's work area.
pub fn initial_size(saved: Option<(f32, f32)>, work: Option<(f32, f32)>) -> (f32, f32) {
    let first = |share: f32, i: fn((f32, f32)) -> f32, screen: f32| {
        (screen * share)
            .clamp(i(ENOUGH), i(MAX_FIRST))
            .min(screen * MOST)
            .max(i(MIN))
            .round()
    };
    let Some((sw, sh)) = work else {
        return saved.map_or(DEFAULT, |(w, h)| (w.max(MIN.0), h.max(MIN.1)));
    };
    let new = (first(SHARE.0, |s| s.0, sw), first(SHARE.1, |s| s.1, sh));
    match saved {
        Some(s) if !was_never_chosen(s, (sw, sh)) => {
            // from a bigger screen: as large as a first start, not all over this one
            let kept = |v: f32, min: f32, screen: f32, new: f32| {
                if v > screen {
                    new
                } else {
                    v.max(min)
                }
            };
            (kept(s.0, MIN.0, sw, new.0), kept(s.1, MIN.1, sh, new.1))
        }
        _ => new,
    }
}

/// Up to 1.2.0 Beta7 the first window took 80 % of the screen, and that size was then saved like one the
/// user had chosen.
fn was_never_chosen(saved: (f32, f32), work: (f32, f32)) -> bool {
    let old = |screen: f32, min: f32, max: f32| (screen * 0.8).min(max).max(min).min(screen);
    (saved.0 - old(work.0, 820.0, 1600.0)).abs() <= 2.0 && (saved.1 - old(work.1, 600.0, 1000.0)).abs() <= 2.0
}

/// Top-left that centers a window of `size` in the work area at `origin` with `area`.
pub fn centered(origin: (f32, f32), area: (f32, f32), size: (f32, f32)) -> (f32, f32) {
    (
        origin.0 + ((area.0 - size.0) / 2.0).max(0.0),
        origin.1 + ((area.1 - size.1) / 2.0).max(0.0),
    )
}

/// Linux: only the window library knows the screen and its scale, and it says so only once its event loop
/// runs, just before it makes the window. The window manager places the window.
#[cfg(target_os = "linux")]
pub struct FitScreen;

#[cfg(target_os = "linux")]
impl slint::winit_030::CustomApplicationHandler for FitScreen {
    fn resumed(&mut self, event_loop: &slint::winit_030::winit::event_loop::ActiveEventLoop) -> slint::winit_030::EventResult {
        use slint::ComponentHandle;
        // without a primary screen X11 names a made-up one of 1x1
        let screen = event_loop
            .primary_monitor()
            .into_iter()
            .chain(event_loop.available_monitors())
            .find(|m| m.size().width > 1);
        if let Some(m) = screen {
            let area = m.size().to_logical::<f32>(m.scale_factor());
            crate::with_app(move |a| {
                let (w, h) = initial_size(crate::saved_size(), Some((area.width, area.height)));
                a.w.window().set_size(slint::LogicalSize::new(w, h));
                crate::gui_log(&format!("window {w}x{h} on a screen of {}x{}", area.width, area.height));
            });
        }
        slint::winit_030::EventResult::Propagate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_start_leaves_the_desktop_in_sight() {
        for (screen, want) in [
            // 1920x1080 at 100% (taskbar 48)
            ((1920.0, 1032.0), (1229.0, 722.0)),
            // 2560x1600 at 150%
            ((1706.7, 1018.7), (1092.0, 713.0)),
            // 1920x1080 at 125% and at 150%: enough for the pages, never all of the screen
            ((1536.0, 816.0), (983.0, 640.0)),
            ((1280.0, 672.0), (960.0, 605.0)),
            // a 4K screen at 100%: no more than the pages can use
            ((3840.0, 2112.0), MAX_FIRST),
            // smaller than the smallest window: that wins (it can still be moved)
            ((800.0, 560.0), MIN),
        ] {
            assert_eq!(initial_size(None, Some(screen)), want, "{screen:?}");
        }
        assert_eq!(initial_size(None, None), DEFAULT);
    }

    #[test]
    fn a_size_the_user_chose_is_kept() {
        let laptop = Some((1706.7, 1018.7));
        assert_eq!(initial_size(Some((1100.0, 700.0)), laptop), (1100.0, 700.0));
        assert_eq!(
            initial_size(Some((1650.0, 1000.0)), laptop),
            (1650.0, 1000.0),
            "nearly all of the screen"
        );
        // older versions' minimum was bigger; a tiny saved size grows to the minimum
        assert_eq!(initial_size(Some((300.0, 200.0)), laptop), MIN);
        assert_eq!(initial_size(Some((1000.0, 500.0)), None), (1000.0, 600.0));
        // saved on a big monitor, now on a laptop
        assert_eq!(initial_size(Some((2400.0, 1400.0)), Some((1536.0, 816.0))), (983.0, 640.0));
        assert_eq!(initial_size(Some((1200.0, 1400.0)), Some((1536.0, 816.0))), (1200.0, 640.0));
    }

    /// The 80 % that older versions opened with were saved when the window was closed.
    #[test]
    fn the_large_first_window_of_older_versions_is_not_kept() {
        let laptop = Some((1706.7, 1018.7));
        assert_eq!(initial_size(Some((1365.0, 815.0)), laptop), initial_size(None, laptop));
        let small = Some((1280.0, 672.0));
        assert_eq!(initial_size(Some((1024.0, 600.0)), small), initial_size(None, small));
        assert_eq!(
            initial_size(Some((1365.0, 780.0)), laptop),
            (1365.0, 780.0),
            "made less high by the user"
        );
    }

    #[test]
    fn centering() {
        assert_eq!(centered((0.0, 0.0), (1920.0, 1032.0), (1280.0, 820.0)), (320.0, 106.0));
        // taskbar on the left/top: the work area's origin is not 0
        assert_eq!(centered((60.0, 0.0), (1860.0, 1080.0), (1860.0, 1200.0)), (60.0, 0.0));
    }
}
