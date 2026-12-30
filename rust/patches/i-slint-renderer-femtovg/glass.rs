// SPDX-License-Identifier: GPL-3.0-only

//! Lumi: how strongly a rectangle with a `backdrop-blur` bends what lies under it. Slint has no
//! property for that, so the application sets one style for its window (`set_style`); the shape of
//! each pane comes from the rectangle itself. Without a style everything is plain Slint.

use i_slint_core::graphics::{Rgba8Pixel, SharedPixelBuffer};
use std::cell::{Cell, RefCell};

/// What a pane of one kind is like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The width of the curved rim.
    pub band: f32,
    /// How far the very edge moves what is seen through it.
    pub bend: f32,
    /// How much of the pane's own colour lies over what is seen in its middle, 0 to 1.
    pub own: f32,
}

/// The strip across the top of the window and the bar with the tabs: clear, what goes on under them is only covered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clear {
    /// How soft it shows things (a standard deviation).
    pub soft: f32,
    pub tint: f32,
    pub own: f32,
    pub spread: f32,
}

/// Lengths in logical pixels, the rest as in [`femtovg::Lens`] and [`femtovg::Frost`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// The strip across the top of the window, and the rim of buttons.
    pub strip: Shape,
    pub clear: Clear,
    /// Dialogs, lists and notes: with words to read.
    pub dialog: Shape,
    /// How far the colors part, as a part of `bend`.
    pub spread: f32,
    /// How soft the middle of a pane is (a standard deviation); buttons are clear.
    pub frost: f32,
    pub tint: f32,
    pub keep: f32,
    pub lively: f32,
    pub calm: f32,
    /// How much of the window's light a dialog's dim layer takes, 0 to 1. Through a dialog the page is
    /// seen as it was.
    pub dim: f32,
}

/// Dialogs have rounder corners than lists and notes, over which nothing is dimmed (logical pixels).
const DIALOG_RADIUS: f32 = 17.;
/// A blur softer than this (logical pixels) makes a pane; a button asks for hardly any: it is clear.
const CLEAR: f32 = 1.;

/// Blurs from here on (logical pixels) up to 0.1 more make a drop that is moved over things, 0.1 to 0.2 more one
/// that a finger holds; how far past the start says how much of it there is.
const DROP: f32 = 0.1;

/// A blur like this: the bar with the tabs, a clear pane.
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

/// Not a button: those lie on their own ground and stay lenses.
pub(crate) fn is_pane(sigma: f32, radius: f32, scale: f32) -> bool {
    radius <= 0. || sigma / scale >= CLEAR
}

/// The lens of a pane of this size, all in physical pixels: small panes are curved less deep and
/// bend less, so their middle stays flat enough to read. Square corners: a strip across the top of the
/// window, whose other edges are the window's; only the lower one is one of glass.
pub(crate) fn lens(width: f32, height: f32, radius: f32, sigma: f32, scale: f32) -> Option<femtovg::Lens> {
    let style = STYLE.get()?;
    let half = width.min(height) / 2.;
    // a button lies over nothing but its own ground: it must not be bent past that
    let small = !is_pane(sigma, radius, scale);
    if let Some((moved, held)) = drop_state(sigma / scale).filter(|_| radius > 0.) {
        let band = (16. * scale).min(half * 0.6);
        return (band >= 1.).then(|| femtovg::Lens {
            radius: radius.min(half).max(1.),
            band,
            bend: (30. * scale).min(half * 1.1) * moved,
            spread: 0.5,
            gain: 1.,
            drop: Some(band * 0.35 * held),
            beyond: 0.,
            frost: None,
        });
    }
    let bar = BAR.contains(&(sigma / scale));
    let small = small && !bar;
    let clear = radius <= 0. || bar;
    let shape = if small || radius <= 0. { style.strip } else { style.dialog };
    let band = (shape.band * scale).min(half * if small { 0.5 } else { 0.84 });
    if band.is_nan() || band < 1. {
        return None;
    }
    let dialog = radius / scale > DIALOG_RADIUS && !small;
    Some(femtovg::Lens {
        radius: radius.min(half).max(1.),
        band,
        bend: (shape.bend * scale).min(half * if small { 0.75 } else { 2.1 }),
        spread: if clear { style.clear.spread } else { style.spread },
        drop: None,
        gain: if dialog { 1. / (1. - style.dim) } else { 1. },
        beyond: if radius > 0. { 0. } else { 40. * scale },
        frost: (!small).then(|| femtovg::Frost {
            sigma: if clear { style.clear.soft } else { style.frost } * scale,
            tint: if clear { style.clear.tint } else { style.tint },
            own: if clear { style.clear.own } else { shape.own },
            keep: style.keep,
            lively: if clear { 1. } else { style.lively },
            calm: if clear { 0. } else { style.calm },
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const STYLE: Style = Style {
        strip: Shape { band: 16., bend: 30., own: 0.5 },
        clear: Clear { soft: 1., tint: 0.3, own: 0.55, spread: 0.4 },
        dialog: Shape { band: 20., bend: 40., own: 0.6 },
        spread: 0.2,
        frost: 10.,
        tint: 0.2,
        keep: 0.9,
        lively: 1.5,
        calm: 0.5,
        dim: 0.5,
    };

    #[test]
    fn small_panes_are_curved_less() {
        assert_eq!(lens(400., 300., 18., 11., 1.), None, "plain without a style");
        set_style(Some(STYLE));
        let dialog = lens(800., 600., 27., 16., 1.5).unwrap();
        assert_eq!((dialog.radius, dialog.band, dialog.bend), (27., 30., 60.));
        assert_eq!(dialog.frost.map(|f| (f.sigma, f.own)), Some((15., 0.6)));
        let chip = lens(120., 30., 40., 0.6, 1.5).unwrap();
        assert_eq!(chip.radius, 15.);
        assert!(chip.band <= 7.5 && chip.bend < 15. && chip.gain == 1. && chip.frost.is_none());
        let key = lens(81., 81., 40.5, 0.6, 1.5).unwrap();
        assert!(key.frost.is_none(), "a large round key is a button, not a pane");
        assert_eq!((dialog.beyond, dialog.gain), (0., 2.));
        assert_eq!(lens(200., 300., 12., 11., 1.).unwrap().gain, 1., "a list");
        let strip = lens(800., 48., 0., 11., 1.).unwrap();
        assert!(strip.beyond > 0., "a strip has only its lower edge");
        assert_eq!((strip.band, strip.frost.map(|f| (f.own, f.sigma, f.calm))), (16., Some((0.55, 1., 0.))));
        assert_eq!(lens(800., 1., 9., 11., 1.), None);
        let bar = lens(332., 56., 28., 0.75, 1.).unwrap();
        assert_eq!((bar.beyond, bar.spread, bar.frost.map(|f| f.own)), (0., 0.4, Some(0.55)));
        // the drop around the open tab: at rest it bends nothing
        let drop = |blur: f32| lens(200., 64., 32., blur * 2., 2.).map(|l| (l.bend, l.drop.unwrap())).unwrap();
        assert_eq!(drop(0.1), (0., 0.));
        assert!(drop(0.2).0 > 30. && drop(0.2).1 == 0.);
        assert!(drop(0.3).0 == 0. && drop(0.3).1 > 5.);
        assert_eq!(chip.drop, None);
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
