//! 液态玻璃 with the glass of macOS itself (macOS 26 and later). The renderer parts each frame at its topmost
//! pane (`glass::set_host` in rust/patches); here that pane is a view of the system over the window's
//! picture, and what stands on the pane is a picture over that view. Older systems keep the app's own glass,
//! and so do the panes under the topmost one and the buttons.

use i_slint_renderer_femtovg::glass::{self, Above};
use objc2::rc::Retained;
use objc2::runtime::AnyClass;
use objc2::{define_class, msg_send, AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBitmapImageRep, NSColor,
    NSDeviceRGBColorSpace, NSGlassEffectView, NSGlassEffectViewStyle, NSImage, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// Whether this macOS has glass.
pub fn available() -> bool {
    AnyClass::get(c"NSGlassEffectView").is_some()
}

define_class!(
    /// Lies over the whole window and lets every click through to it.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "LumiGlassCover"]
    struct Cover;

    impl Cover {
        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, _point: NSPoint) -> Option<Retained<NSView>> {
            None
        }
    }
);

impl Cover {
    fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSView's own initializer
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

struct Pane {
    cover: Retained<Cover>,
    glass: Retained<NSGlassEffectView>,
    words: Retained<NSView>,
}

impl Pane {
    fn new(mtm: MainThreadMarker, window: &NSView, level: i32, dark: bool) -> Self {
        let cover = Cover::new(mtm, window.bounds());
        let glass = NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(mtm), window.bounds());
        // not Clear: it only bends what is under it, and the words there mix with the dialog's
        glass.setStyle(NSGlassEffectViewStyle::Regular);
        // left alone it is darker than a light page; 标准 has more of the pane's own colour
        let own = match (dark, level > 1) {
            (true, true) => None,
            (true, false) => Some((0.19, 0.5)),
            (false, true) => Some((1.0, 0.5)),
            (false, false) => Some((1.0, 0.7)),
        };
        if let Some((white, alpha)) = own {
            glass.setTintColor(Some(&NSColor::colorWithWhite_alpha(white, alpha)));
        }
        let words = NSView::initWithFrame(NSView::alloc(mtm), window.bounds());
        words.setWantsLayer(true);
        cover.addSubview(&glass);
        cover.addSubview(&words);
        // the app's look, which need not be the system's
        // SAFETY: names that AppKit exports
        let name = unsafe {
            if dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        cover.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
        window.addSubview(&cover);
        Pane { cover, glass, words }
    }

    fn show(&self, window: &NSView, above: &Above) {
        let scale = f64::from(above.scale.max(0.1));
        let all = window.bounds();
        self.cover.setFrame(all);
        let (width, height) = (f64::from(above.width) / scale, f64::from(above.height) / scale);
        // rows go up in a view that is not flipped
        let place = NSRect::new(
            NSPoint::new(f64::from(above.x) / scale, all.size.height - f64::from(above.y) / scale - height),
            NSSize::new(width, height),
        );
        self.glass.setFrame(place);
        self.glass.setCornerRadius(f64::from(above.radius) / scale);
        self.glass.setAlphaValue(f64::from(above.opacity));
        self.words.setFrame(place);
        if let (Some(layer), Some(image)) = (self.words.layer(), picture(above)) {
            // SAFETY: a layer takes an NSImage as its contents
            unsafe { layer.setContents(Some(&image)) };
        }
        self.cover.setHidden(false);
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        self.cover.removeFromSuperview();
    }
}

fn picture(above: &Above) -> Option<Retained<NSImage>> {
    let (width, height) = (above.pixels.width() as isize, above.pixels.height() as isize);
    // SAFETY: without planes AppKit makes room for the pixels itself; the numbers fit each other
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            width,
            height,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            width * 4,
            32,
        )
    }?;
    let bytes = above.pixels.as_bytes();
    let to = rep.bitmapData();
    if to.is_null() {
        return None;
    }
    // SAFETY: `width * 4` bytes a row and `height` rows, as asked for above
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), to, bytes.len()) };
    let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(width as f64, height as f64));
    image.addRepresentation(&rep);
    Some(image)
}

/// Shows the topmost pane of this window with the system's glass from the next frame on; level 0 takes it away.
pub fn host(ns_view: isize, level: i32, dark: bool) {
    let window = (level > 0 && ns_view != 0 && available()).then_some(ns_view as *mut NSView);
    // SAFETY: the NSView of the main window, asked for just now on the UI thread; kept alive from here on
    let window = window.and_then(|v| unsafe { Retained::retain(v) });
    let (Some(window), Some(mtm)) = (window, MainThreadMarker::new()) else {
        return glass::set_host(None);
    };
    let mut pane: Option<Pane> = None;
    glass::set_host(Some(Box::new(move |above| match above {
        Some(above) => pane
            .get_or_insert_with(|| Pane::new(mtm, &window, level, dark))
            .show(&window, &above),
        None => pane = None,
    })));
}
