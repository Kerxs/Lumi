// SPDX-License-Identifier: GPL-3.0-only

//! Lumi: how strongly a rectangle with a `backdrop-blur` bends what lies under it. Slint has no
//! property for that, so the application sets one style for its window (`set_style`); the shape of
//! each pane comes from the rectangle itself. Without a style everything is plain Slint.

use i_slint_core::graphics::{Rgba8Pixel, SharedPixelBuffer};
use std::cell::{Cell, RefCell};

/// The bar with the tabs, the one pane of glass: clear, what goes on under it is only covered; its edge bends and
/// parts the light. Lengths in logical pixels, the rest as in [`femtovg::Lens`] and [`femtovg::Frost`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// The width of the curved rim.
    pub band: f32,
    /// How far the very edge moves what is seen through it.
    pub bend: f32,
    /// How far the colors part, as a part of `bend`.
    pub spread: f32,
    /// How soft it shows things (a standard deviation).
    pub soft: f32,
    /// The pane's own colour, and how much of it lies over what is seen, 0 to 1.
    pub tint: f32,
    pub own: f32,
    pub keep: f32,
}

/// Blurs from here on (logical pixels) up to 0.1 more make a drop that is moved over things, 0.1 to 0.2 more one
/// that a finger holds; how far past the start says how much of it there is.
const DROP: f32 = 0.1;

/// A blur like this: the bar with the tabs. Any other stays a plain blur.
const BAR: std::ops::Range<f32> = 0.6..0.9;

/// How far a drop is moved and held, 0 to 1.
fn drop_state(blur: f32) -> Option<(f32, f32)> {
    let k = (blur - DROP) * 10.;
    (-0.01..2.01).contains(&k).then(|| if k <= 1. { (k.max(0.), 0.) } else { (0., (k - 1.).min(1.)) })
}

/// A pane that the system draws, and what stands on it. Physical pixels, from the window's top left.
pub struct Above {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    /// Pixels per logical pixel.
    pub scale: f32,
    /// Below 1 while it comes and goes.
    pub opacity: f32,
    /// What was drawn over the pane: premultiplied, the size of the pane in whole pixels.
    pub pixels: SharedPixelBuffer<Rgba8Pixel>,
}

/// Shows the pane between the window's own picture and `Above::pixels`; `None`: there is no pane.
pub type Host = Box<dyn FnMut(Option<Above>)>;

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
    /// How many panes the last frame had.
    static PANES: Cell<usize> = const { Cell::new(0) };
    static STYLE: Cell<Option<Style>> = const { Cell::new(None) };
    static READY: Cell<bool> = const { Cell::new(false) };
}

/// Whether a window of this thread is drawn by this renderer: without a graphics card Slint falls
/// back to one that draws neither blur nor lens.
pub fn ready() -> bool {
    READY.get()
}

pub(crate) fn set_ready() {
    READY.set(true);
}

/// For every pane drawn from now on; the window has to be drawn again to show it.
pub fn set_style(style: Option<Style>) {
    STYLE.set(style);
}

/// A system with glass of its own can only lay it over a finished picture, but what stands on a pane is in
/// the same picture as what lies under it. With a host the renderer parts the frame at its last pane (the
/// one over all others): what comes after it goes to a picture of its own. The other panes stay lenses.
pub fn set_host(host: Option<Host>) {
    if let Some(mut old) = HOST.replace(host) {
        old(None);
    }
}

/// Whether panes are glass.
pub(crate) fn styled() -> bool {
    STYLE.get().is_some()
}

pub(crate) fn hosted() -> bool {
    styled() && HOST.with_borrow(Option::is_some)
}

pub(crate) fn show(above: Option<Above>) {
    // not borrowed while it runs: it may set another one
    if let Some(mut host) = HOST.take() {
        host(above);
        HOST.with_borrow_mut(|h| {
            h.get_or_insert(host);
        });
    }
}

/// How many panes the frame is taken to have: as many as the one before.
pub(crate) fn expected() -> usize {
    PANES.get()
}

/// False when it was another number: the frame was parted at the wrong pane.
pub(crate) fn counted(panes: usize) -> bool {
    PANES.replace(panes) == panes
}

/// The bar, not the drop on it.
pub(crate) fn is_pane(sigma: f32, scale: f32) -> bool {
    BAR.contains(&(sigma / scale))
}

/// The lens of a pane of this size, all in physical pixels: small ones are curved less deep and bend less.
pub(crate) fn lens(width: f32, height: f32, radius: f32, sigma: f32, scale: f32) -> Option<femtovg::Lens> {
    let style = STYLE.get()?;
    let half = width.min(height) / 2.;
    let plain = femtovg::Lens {
        radius: radius.min(half).max(1.),
        band: 0.,
        bend: 0.,
        spread: 0.,
        gain: 1.,
        drop: None,
        beyond: 0.,
        frost: None,
    };
    let lens = if let Some((moved, held)) = drop_state(sigma / scale) {
        // held it is curved all over, or a picture under it would not be bent before the edge cuts it off
        let band = (16. * scale).min(half * 0.6) * (1. - held) + half * 0.96 * held;
        femtovg::Lens {
            band,
            bend: (30. * scale).min(half * 1.1) * moved,
            spread: 0.5,
            // as far as it is curved: a dome, not a flat plate with an edge
            drop: Some(band * held),
            ..plain
        }
    } else if is_pane(sigma, scale) {
        femtovg::Lens {
            band: (style.band * scale).min(half * 0.84),
            bend: (style.bend * scale).min(half * 2.1),
            spread: style.spread,
            frost: Some(femtovg::Frost {
                sigma: style.soft * scale,
                tint: style.tint,
                own: style.own,
                keep: style.keep,
                lively: 1.,
                calm: 0.,
            }),
            ..plain
        }
    } else {
        return None;
    };
    (lens.band >= 1.).then_some(lens)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STYLE: Style = Style { band: 14., bend: 22., spread: 0.4, soft: 1., tint: 0.3, own: 0.55, keep: 0.9 };

    #[test]
    fn only_the_bar_and_its_drop_are_glass() {
        assert_eq!(lens(332., 56., 28., 0.75, 1.), None, "plain without a style");
        set_style(Some(STYLE));
        let bar = lens(498., 84., 60., 1.125, 1.5).unwrap();
        assert_eq!((bar.radius, bar.band, bar.bend, bar.spread, bar.drop), (42., 21., 33., 0.4, None));
        assert_eq!(bar.frost.map(|f| (f.own, f.sigma, f.calm)), Some((0.55, 1.5, 0.)));
        assert!(is_pane(1.125, 1.5) && !is_pane(0.3, 1.5));
        assert_eq!(lens(800., 600., 27., 16., 1.5), None, "a dialog is flat");
        assert_eq!(lens(120., 30., 40., 0.6, 1.5), None, "a button too");
        assert_eq!(lens(800., 1., 9., 0.75, 1.), None);
        // the drop around the open tab: at rest it bends nothing
        let drop = |blur: f32| lens(200., 64., 32., blur * 2., 2.).map(|l| (l.bend, l.drop.unwrap(), l.band)).unwrap();
        assert_eq!((drop(0.1).0, drop(0.1).1), (0., 0.));
        assert!(drop(0.2).0 > 30. && drop(0.2).1 == 0.);
        let held = drop(0.3);
        assert!(held.0 == 0. && held.1 > held.2 * 0.9, "curved over all of its rim: {held:?}");
        set_style(None);
    }

    #[test]
    fn the_frame_is_parted_only_for_a_host_and_a_style() {
        assert!(!hosted());
        let calls = std::rc::Rc::new(Cell::new(0));
        let seen = calls.clone();
        set_host(Some(Box::new(move |above| {
            assert!(above.is_none());
            seen.set(seen.get() + 1);
        })));
        assert!(!hosted(), "no glass");
        set_style(Some(STYLE));
        assert!(hosted());
        show(None);
        assert!(hosted(), "still there after a frame");
        assert!(!counted(2) && counted(2) && expected() == 2);
        set_host(None);
        assert_eq!(calls.get(), 2, "the old one is told to take its pane away");
        assert!(!hosted());
        set_style(None);
        counted(0);
    }
}
