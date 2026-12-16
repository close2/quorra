//! `NSView`'s `CADisplayLink` (macOS 14): a callback on the main run loop at every refresh of
//! the display the view is on, following the view when the window moves between displays.
#![expect(
    unsafe_code,
    reason = "Objective-C messages are unsafe calls; each block says what it relies on"
)]

use std::cell::Cell;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::NSView;
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes};
use objc2_quartz_core::{CADisplayLink, CAFrameRateRange};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::{IDLE_BEATS, Unavailable};

/// What the link's callback and the window share. Main thread only, so cells suffice.
pub(crate) struct Shared {
    /// Refreshes seen.
    beats: Cell<u64>,
    /// The last refresh the window was woken for.
    woken: Cell<u64>,
    /// Whether a frame is wanted at the next refresh.
    wanted: Cell<bool>,
    /// Refreshes in a row nobody wanted a frame for.
    idle: Cell<u32>,
    /// One refresh, in seconds, as the link last stated it.
    period: Cell<f64>,
    /// What makes the window's event loop come round.
    wake: Box<dyn Fn() + Send>,
}

define_class!(
    /// The object a `CADisplayLink` calls: Objective-C takes a target and a selector, not a
    /// closure.
    // SAFETY: the superclass is `NSObject`, which `define_class` extends and which needs no
    // AppKit; `Target` adds no `Drop`, only ivars of cells and a closure, and `MainThreadOnly`
    // below keeps its instances, and so the non-`Send` `Rc` ivar, on the main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "QuorraDisplayLinkTarget"]
    #[ivars = Rc<Shared>]
    struct Target;

    impl Target {
        // SAFETY: `CADisplayLink` calls its target's selector as `-(void)selector:(CADisplayLink
        // *)link`, which is `beat`'s signature, and it calls on the main run loop the link was
        // added to, the thread `MainThreadOnly` requires. The body reads and writes `Cell`s
        // and calls the host's `wake`; its one call into the link, `setPaused`, is a message
        // `CADisplayLink` allows from its own callback, so the link is not re-entered.
        #[unsafe(method(beat:))]
        fn beat(&self, link: &CADisplayLink) {
            let shared = self.ivars();
            let beats = shared.beats.get().saturating_add(1);
            shared.beats.set(beats);
            let period = link.targetTimestamp() - link.timestamp();
            shared.period.set(period);
            if shared.wanted.get() {
                shared.idle.set(0);
                shared.woken.set(beats);
                (shared.wake)();
                return;
            }
            let idle = shared.idle.get().saturating_add(1);
            shared.idle.set(idle);
            if idle >= IDLE_BEATS {
                link.setPaused(true);
            }
        }
    }

    // SAFETY: `Target` is an `NSObject` subclass, so it conforms to `NSObjectProtocol`, and it
    // overrides none of that protocol's methods.
    unsafe impl NSObjectProtocol for Target {}
);

impl Target {
    fn new(mtm: MainThreadMarker, shared: Rc<Shared>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(shared);
        // SAFETY: `NSObject`'s `init` on a freshly allocated instance whose ivars are set.
        unsafe { msg_send![super(this), init] }
    }
}

/// A running or paused link, and what it shares with its callback.
pub(crate) struct Link {
    link: Retained<CADisplayLink>,
    shared: Rc<Shared>,
}

impl Link {
    pub(crate) fn on(
        window: &impl HasWindowHandle,
        wake: Box<dyn Fn() + Send>,
    ) -> Result<Self, Unavailable> {
        let mtm = MainThreadMarker::new().ok_or(Unavailable::NotMainThread)?;
        let handle = window.window_handle().map_err(|_| Unavailable::NotNative)?;
        let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
            return Err(Unavailable::NotNative);
        };
        // SAFETY: an AppKit window handle's `ns_view` is a valid `NSView` for as long as the
        // handle borrows the window, which outlives this call; the reference is not kept.
        let view: &NSView = unsafe { appkit.ns_view.cast::<NSView>().as_ref() };
        let selector = sel!(displayLinkWithTarget:selector:);
        if !view.respondsToSelector(selector) {
            return Err(Unavailable::TooOld);
        }
        let shared = Rc::new(Shared {
            beats: Cell::new(0),
            woken: Cell::new(0),
            wanted: Cell::new(false),
            idle: Cell::new(0),
            period: Cell::new(0.0),
            wake,
        });
        let target = Target::new(mtm, Rc::clone(&shared));
        // SAFETY: `target` is a `Target`, which implements `beat:` taking the link, and the
        // selector names that method; the link retains its target. Checked above that the view
        // answers the message, which is macOS 14's.
        let link = unsafe { view.displayLinkWithTarget_selector(&target, sel!(beat:)) };
        // ProMotion lowers a link's rate unless the link asks for the panel's top rate, and a
        // minimum of 60 would let the system settle there (ADR 2857 decision 1); a display
        // slower than this clamps it to its own.
        link.setPreferredFrameRateRange(CAFrameRateRange {
            minimum: 80.0,
            maximum: 120.0,
            preferred: 120.0,
        });
        link.setPaused(true);
        // SAFETY: the main run loop, from the main thread (`mtm` above). The common modes, so
        // the link also runs while AppKit tracks a resize or a menu.
        unsafe {
            link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
        }
        Ok(Self { link, shared })
    }

    pub(crate) fn beats(&self) -> u64 {
        self.shared.beats.get()
    }

    pub(crate) fn answered(&self) -> u64 {
        self.shared.woken.get()
    }

    pub(crate) fn period(&self) -> Option<std::time::Duration> {
        let seconds = self.shared.period.get();
        (seconds.is_finite() && seconds > 0.0).then(|| std::time::Duration::from_secs_f64(seconds))
    }

    pub(crate) fn running(&self) -> bool {
        !self.link.isPaused()
    }

    pub(crate) fn listen(&self) {
        // Activity, whether or not a frame is wanted at the next refresh: a window drawing on its
        // input's events never wants one, and a link that counted those refreshes as idle paused
        // in the middle of a gesture and took a refresh or two to start again.
        self.shared.idle.set(0);
        if self.link.isPaused() {
            self.link.setPaused(false);
        }
    }

    pub(crate) fn want(&self, wanted: bool) {
        self.shared.wanted.set(wanted);
        if wanted && self.link.isPaused() {
            self.shared.idle.set(0);
            self.link.setPaused(false);
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        // Takes the link off the run loop and releases its target, which holds `shared`.
        self.link.invalidate();
    }
}
