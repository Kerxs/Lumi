//! The hot fix download in the title bar (1.1.0): the icon's ring of light turns smoothly into a
//! ring that fills with the download; when the hot fix is ready the ring pulses once and the
//! notice grows out of the icon to the middle of the window (`HotfixReveal`, dialogs.slint). When
//! the notice is closed the progress ring turns back into the icon.
//!
//! The progress ring lies on the icon's own (`render_icon.RADIUS`), so the change is a cross-fade.
//! A timer steps the animation only while something moves (no endless animation); with 界面动画
//! off nothing changes and the notice simply opens.

use crate::app::{with_app, App};
use slint::{ComponentHandle, SharedString, Timer, TimerMode};
use std::cell::RefCell;
use std::time::{Duration, Instant};

const RADIUS: f32 = 35.0;
const MORPH: f32 = 0.40; // seconds, icon <-> progress ring
const FILL: f32 = 0.15; // seconds for the arc to catch up with the download
const PULSE: f32 = 0.24;
const FRAME: Duration = Duration::from_millis(16);

/// The progress arc: clockwise from the top, `p` of the way round (a full circle at 1).
pub fn arc(p: f32) -> String {
    let p = p.clamp(0.0, 1.0);
    if p <= 0.001 {
        return String::new();
    }
    let (cx, cy, r) = (64.0f32, 64.0f32, RADIUS);
    if p >= 0.999 {
        return format!("M {cx} {} A {r} {r} 0 1 1 {cx} {} A {r} {r} 0 1 1 {cx} {}", cy - r, cy + r, cy - r);
    }
    let a = -std::f32::consts::FRAC_PI_2 + p * std::f32::consts::TAU;
    let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
    format!("M {cx} {} A {r} {r} 0 {} 1 {x:.2} {y:.2}", cy - r, if p > 0.5 { 1 } else { 0 })
}

fn ease(t: f32) -> f32 {
    // ease-in-out (cubic)
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

#[derive(Default)]
struct State {
    /// The change, 0 icon .. 1 progress ring, and where it is heading.
    t: f32,
    to: f32,
    /// What the arc shows, and the download it follows.
    shown: f32,
    progress: f32,
    /// The hot fix is ready and its notice is waiting: (label, notes).
    notice: Option<(String, String)>,
    pulse_from: Option<Instant>,
    last: Option<Instant>,
    watching: bool,
    /// The interface script's `hotfix-demo`: a made-up 2-second download (no network).
    demo: Option<Instant>,
}

const DEMO: f32 = 2.0;

/// `hotfix-demo` (uiscript.rs): play the download and the notice as they would look.
pub fn demo(a: &App) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.watching = true;
        s.demo = Some(Instant::now());
    });
    kick(a);
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
    static TIMER: Timer = Timer::default();
}

fn motion(a: &App) -> bool {
    a.w.global::<crate::Theme>().get_motion()
}

/// The background refresh started: follow the download.
pub fn watch(a: &App) {
    STATE.with(|s| s.borrow_mut().watching = true);
    kick(a);
}

/// The refresh ended. `notice`: a hot fix is ready whose notice has not been shown.
pub fn finished(a: &mut App, notice: Option<(String, String)>) {
    let had = STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.watching = false;
        if notice.is_some() {
            // ready: the ring (fills at once if nothing had to be downloaded), then the notice
            s.to = 1.0;
            s.progress = 1.0;
        } else if s.notice.is_none() {
            s.to = 0.0;
        }
        s.notice = notice;
        s.notice.is_some()
    });
    if had && !motion(a) {
        open_notice(a);
        return;
    }
    kick(a);
}

/// The notice was closed: back to the icon.
pub fn closed(a: &App) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.to = 0.0;
        s.shown = 0.0;
        s.progress = 0.0;
    });
    kick(a);
}

fn open_notice(a: &mut App) {
    let Some((label, notes)) = STATE.with(|s| s.borrow_mut().notice.take()) else {
        return;
    };
    let c = a.ctl();
    c.set_hotfix_label(label.into());
    c.set_hotfix_notes(notes.into());
    c.set_hotfix_open(true);
}

fn kick(a: &App) {
    if !motion(a) {
        // no animation: the plain icon; a ready notice opens straight away (finished)
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.t = 0.0;
            s.to = 0.0;
        });
        draw(a);
        return;
    }
    TIMER.with(|t| {
        if !t.running() {
            STATE.with(|s| s.borrow_mut().last = Some(Instant::now()));
            t.start(TimerMode::Repeated, FRAME, || with_app(tick));
        }
    });
}

fn tick(a: &mut App) {
    let splash_done = a.w.get_splash_done();
    let (moving, open) = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let now = Instant::now();
        let dt = s.last.map(|l| (now - l).as_secs_f32()).unwrap_or(0.0).min(0.1);
        s.last = Some(now);
        if let Some(d) = s.demo {
            let p = (now - d).as_secs_f32() / DEMO;
            s.to = 1.0;
            s.progress = p.min(1.0);
            if p >= 1.0 {
                s.demo = None;
                s.watching = false;
                s.notice = Some((
                    xxt_core::hotpatch::label(&xxt_core::telemetry::app_version(), 1),
                    "解决了一些已知问题。".to_string(),
                ));
            }
        } else if s.watching {
            if let Some(p) = xxt_core::hotpatch::download_progress() {
                s.to = 1.0;
                s.progress = p;
            }
        }
        // the morph
        let step = dt / MORPH;
        if s.t < s.to {
            s.t = (s.t + step).min(s.to);
        } else if s.t > s.to {
            s.t = (s.t - step).max(s.to);
        }
        // the arc follows the download smoothly, once the ring is there
        if s.t >= 1.0 {
            let k = (dt / FILL).min(1.0);
            s.shown += (s.progress - s.shown) * k;
            if (s.progress - s.shown).abs() < 0.002 {
                s.shown = s.progress;
            }
        }
        // full ring and a waiting notice: pulse once, then open it
        let mut open = false;
        if s.notice.is_some() && s.t >= 1.0 && s.shown >= 1.0 && splash_done {
            match s.pulse_from {
                None => s.pulse_from = Some(now),
                Some(p) if (now - p).as_secs_f32() >= PULSE => {
                    s.pulse_from = None;
                    open = true;
                }
                _ => {}
            }
        }
        let moving = s.watching || s.t != s.to || s.shown != s.progress || s.notice.is_some() || s.pulse_from.is_some();
        (moving, open)
    });
    draw(a);
    if open {
        open_notice(a);
    }
    if !moving {
        TIMER.with(|t| t.stop());
    }
}

fn draw(a: &App) {
    let (t, shown, pulse) = STATE.with(|s| {
        let s = s.borrow();
        let pulse = s
            .pulse_from
            .map(|p| (p.elapsed().as_secs_f32() / PULSE).min(1.0))
            .map(|u| 1.0 + 0.14 * (u * std::f32::consts::PI).sin())
            .unwrap_or(1.0);
        (s.t, s.shown, pulse)
    });
    let c = a.ctl();
    let e = ease(t);
    c.set_hotfix_badge(t > 0.0);
    c.set_hotfix_shape(SharedString::from(arc(1.0)));
    c.set_hotfix_morph(e);
    c.set_hotfix_arc(SharedString::from(if t >= 1.0 { arc(shown) } else { String::new() }));
    c.set_hotfix_scale(pulse);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_grows_clockwise_and_closes() {
        assert_eq!(arc(0.0), "");
        assert!(arc(0.25).contains(" 0 0 1 99.00 64.00"), "a quarter: to 3 o'clock, small arc");
        assert!(arc(0.75).contains(" 0 1 1 "), "past half: the large arc");
        assert_eq!(arc(1.0).matches(" A ").count(), 2, "a full circle is two halves");
    }
}
