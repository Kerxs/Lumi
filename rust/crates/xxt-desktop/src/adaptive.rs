//! Window size that fits the screen (no saved size: a share of the work area; a saved size from a
//! bigger monitor or scale is shrunk to fit). All sizes are logical pixels.

/// Smallest window the layout still fits in (ui/app.slint `min-width` / `min-height`).
pub const MIN: (f32, f32) = (820.0, 600.0);
/// The size used when the screen is unknown, and the cap for a first start.
pub const DEFAULT: (f32, f32) = (1280.0, 820.0);
const MAX_FIRST: (f32, f32) = (1600.0, 1000.0);
const SHARE: f32 = 0.8;

/// `saved`: the size kept from last time (None on first start); `work`: the screen's work area.
pub fn initial_size(saved: Option<(f32, f32)>, work: Option<(f32, f32)>) -> (f32, f32) {
    let fit = |v: f32, min: f32, max: f32| v.min(max).max(min).round();
    match (saved, work) {
        (Some((w, h)), Some((sw, sh))) => (fit(w, MIN.0, sw), fit(h, MIN.1, sh)),
        (Some((w, h)), None) => (w.max(MIN.0), h.max(MIN.1)),
        (None, Some((sw, sh))) => (
            fit((sw * SHARE).min(MAX_FIRST.0), MIN.0, sw),
            fit((sh * SHARE).min(MAX_FIRST.1), MIN.1, sh),
        ),
        (None, None) => DEFAULT,
    }
}

/// Top-left that centers a window of `size` in the work area at `origin` with `area`.
pub fn centered(origin: (f32, f32), area: (f32, f32), size: (f32, f32)) -> (f32, f32) {
    (
        origin.0 + ((area.0 - size.0) / 2.0).max(0.0),
        origin.1 + ((area.1 - size.1) / 2.0).max(0.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_start_takes_a_share_of_the_screen() {
        // 1920x1080 at 100% (taskbar 48): 80%, under the cap
        assert_eq!(initial_size(None, Some((1920.0, 1032.0))), (1536.0, 826.0));
        // a 4K screen at 100%: capped
        assert_eq!(initial_size(None, Some((3840.0, 2112.0))), MAX_FIRST);
        // a small laptop at 150% (1280x672 logical): never below the minimum, never off screen
        assert_eq!(initial_size(None, Some((1280.0, 672.0))), (1024.0, 600.0));
        assert_eq!(initial_size(None, None), DEFAULT);
    }

    #[test]
    fn a_saved_size_is_kept_but_shrunk_to_the_screen() {
        assert_eq!(initial_size(Some((1100.0, 700.0)), Some((1920.0, 1032.0))), (1100.0, 700.0));
        // saved on a big monitor, now on a laptop
        assert_eq!(initial_size(Some((2400.0, 1400.0)), Some((1536.0, 816.0))), (1536.0, 816.0));
        // older versions' minimum was bigger; a tiny saved size grows to the minimum
        assert_eq!(initial_size(Some((300.0, 200.0)), Some((1920.0, 1032.0))), MIN);
        // a screen smaller than the minimum: the minimum wins (the window can still be moved)
        assert_eq!(initial_size(Some((1000.0, 700.0)), Some((800.0, 560.0))), MIN);
    }

    #[test]
    fn centering() {
        assert_eq!(centered((0.0, 0.0), (1920.0, 1032.0), (1280.0, 820.0)), (320.0, 106.0));
        // taskbar on the left/top: the work area's origin is not 0
        assert_eq!(centered((60.0, 0.0), (1860.0, 1080.0), (1860.0, 1200.0)), (60.0, 0.0));
    }
}
