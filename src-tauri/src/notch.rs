//! Window beside the MacBook notch (macOS only; Windows never creates it).
//!
//! Contract with the front end (`src/Notch.tsx`, window label `notch`, `index.html?view=notch`):
//! - `notch_set_slots { left, right }` → `Layout | null`. Avatar slots per side (each clamped to
//!   0..=3). `0, 0` hides the window. `null` means no window (no notch screen, setting off, or
//!   not macOS).
//! - `notch_set_panel_height { height }` → nothing. Wanted panel height in points; clamped to
//!   0..=60% of the screen height. The window is this much taller while open (or closing).
//! - `open_main` → nothing. Shows the roster window (same as the tray "열기").
//! - Opening a session in Paseo reuses `open_agent { hostId, agentId }`.
//! - Event `notch-layout` with `Layout`, sent to the notch window whenever the layout changes
//!   (expanded or collapsed, slot counts, panel height, screen change).
//!
//! `Layout` (camelCase JSON, all lengths in CSS px = points). x is measured from the left of the
//! *open* frame (strip and panel together, `frameWidth` wide), whatever frame the window has now:
//! `expanded`, `frameWidth`, `barHeight` (strip height = menu bar height at the notch), `notchX`,
//! `notchWidth`, `stripX`, `stripWidth`, `slotWidth` (one avatar slot), `sidePad` (extra strip
//! beyond the outer slot on a side with slots), `left`, `right` (slots), `panelX`, `panelWidth`
//! (`PANEL_WIDTH`, same as `PANEL_WIDTH` in Notch.tsx), `panelHeight` (below the strip, sent
//! even while collapsed).
//! The window is either the open frame (`frameWidth` x `barHeight + panelHeight`) or exactly the
//! strip, so collapsed it never takes menu bar clicks outside the strip. The front end tells the
//! two apart by its viewport width (open frame = `frameWidth`, strip = `stripWidth`). A side's
//! strip width is `slots * slotWidth + sidePad`, or 0 without slots.
//!
//! Motion: on expand the window grows first, then the event says `expanded: true` and the front
//! end grows the island inside it. On collapse the event says `expanded: false` at once and the
//! window keeps the open frame for `SHRINK_MS` while the front end shrinks the island, then
//! becomes the strip. Expanding again within that time keeps the open frame.
//!
//! Hover is read here from the cursor position, not from web view events (unreliable in a
//! window that never takes focus): 0.2 s over the strip expands, 0.3 s outside both strip and
//! panel collapses. The cursor is sampled every 50 ms only while it is near the window or a
//! hover timer runs; mouse-move monitors (no permission needed) wake the sampler when the cursor
//! comes near. Otherwise it wakes every 10 s (screen changes), or never while the setting is off.

use crate::collect::Signal;
use crate::config::AppConfig;
use serde::Serialize;
use std::sync::{Arc, Mutex, RwLock};
use tauri::{AppHandle, Manager};

pub const SLOT_WIDTH: f64 = 26.0;
pub const SIDE_PAD: f64 = 10.0;
pub const PANEL_WIDTH: f64 = 400.0;
pub const MAX_SIDE_SLOTS: u32 = 3;
pub const EXPAND_MS: u64 = 200;
pub const COLLAPSE_MS: u64 = 300;
/// Longer than the front end's closing motion (250 ms), so the window never cuts the island.
pub const SHRINK_MS: u64 = 280;
pub const EVENT: &str = "notch-layout";
/// Margin around the window inside which the cursor is sampled fast.
pub const NEAR: f64 = 40.0;

/// Cocoa screen coordinates: points, origin at the bottom left of the primary screen.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    // Inclusive: the cursor sits on the screen's top edge (y == maxY) when pushed up.
    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }
}

/// The notch on one screen: its horizontal span and the menu bar height beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Notch {
    pub screen: Rect,
    pub left: f64,
    pub right: f64,
    pub bar: f64,
}

/// From `NSScreen` values: `safeAreaInsets.top` and the widths of the two `auxiliaryTop*Area`
/// rects, which are empty on screens without a notch. Only widths are used so the result does
/// not depend on which coordinate space those rects are in.
pub fn notch_from(screen: Rect, inset_top: f64, left_width: f64, right_width: f64) -> Option<Notch> {
    let (left, right) = (screen.x + left_width, screen.x + screen.w - right_width);
    (inset_top > 0.0 && left_width > 0.0 && right_width > 0.0 && right > left).then_some(Notch { screen, left, right, bar: inset_top })
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub expanded: bool,
    pub frame_width: f64,
    pub bar_height: f64,
    pub notch_x: f64,
    pub notch_width: f64,
    pub strip_x: f64,
    pub strip_width: f64,
    pub slot_width: f64,
    pub side_pad: f64,
    pub left: u32,
    pub right: u32,
    pub panel_x: f64,
    pub panel_width: f64,
    pub panel_height: f64,
}

/// Window frame (the open frame when `open`, else the strip) and the layout inside it.
pub fn layout(n: &Notch, left: u32, right: u32, expanded: bool, open: bool, panel_height: f64) -> (Rect, Layout) {
    let side = |slots: u32| if slots == 0 { 0.0 } else { slots as f64 * SLOT_WIDTH + SIDE_PAD };
    let strip = Rect { x: n.left - side(left), y: 0.0, w: side(left) + (n.right - n.left) + side(right), h: n.bar };
    let center = (n.left + n.right) / 2.0;
    let x = strip.x.min(center - PANEL_WIDTH / 2.0);
    let w = (strip.x + strip.w).max(center + PANEL_WIDTH / 2.0) - x;
    let top = n.screen.y + n.screen.h;
    let frame = if open {
        Rect { x, y: top - n.bar - panel_height, w, h: n.bar + panel_height }
    } else {
        Rect { x: strip.x, y: top - n.bar, w: strip.w, h: n.bar }
    };
    let l = Layout {
        expanded,
        frame_width: w,
        bar_height: n.bar,
        notch_x: n.left - x,
        notch_width: n.right - n.left,
        strip_x: strip.x - x,
        strip_width: strip.w,
        slot_width: SLOT_WIDTH,
        side_pad: SIDE_PAD,
        left,
        right,
        panel_x: center - PANEL_WIDTH / 2.0 - x,
        panel_width: PANEL_WIDTH,
        panel_height,
    };
    (frame, l)
}

/// Is the cursor over the strip, and over the strip or the (expanded) panel.
pub fn hit(n: &Notch, l: &Layout, x: f64, y: f64) -> (bool, bool) {
    let (left, top) = (n.left - l.notch_x, n.screen.y + n.screen.h);
    let strip = Rect { x: left + l.strip_x, y: top - l.bar_height, w: l.strip_width, h: l.bar_height };
    let panel = Rect { x: left + l.panel_x, y: top - l.bar_height - l.panel_height, w: l.panel_width, h: l.panel_height };
    let over_strip = strip.contains(x, y);
    (over_strip, over_strip || (l.expanded && panel.contains(x, y)))
}

/// Expand after `EXPAND_MS` over the strip; collapse after `COLLAPSE_MS` outside strip and panel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hover {
    pub expanded: bool,
    since: Option<u64>,
}

impl Hover {
    /// Returns true when `expanded` flipped.
    pub fn step(&mut self, now_ms: u64, over_strip: bool, inside: bool) -> bool {
        let (wants_flip, delay) = if self.expanded { (!inside, COLLAPSE_MS) } else { (over_strip, EXPAND_MS) };
        if !wants_flip {
            self.since = None;
            return false;
        }
        let since = *self.since.get_or_insert(now_ms);
        if now_ms.saturating_sub(since) < delay {
            return false;
        }
        *self = Hover { expanded: !self.expanded, since: None };
        true
    }
}

/// Everything the window depends on. `target()` is what it should look like; `None` = hidden.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub left: u32,
    pub right: u32,
    pub panel_height: f64,
    pub enabled: bool,
    pub notch: Option<Notch>,
    pub hover: Hover,
    /// While collapsing: when the window may shrink to the strip.
    pub shrink_at: Option<u64>,
    /// What the window was last set to, so unchanged ticks touch nothing.
    pub applied: Option<(Rect, Layout)>,
}

impl State {
    pub fn set_slots(&mut self, left: u32, right: u32) {
        (self.left, self.right) = (left.min(MAX_SIDE_SLOTS), right.min(MAX_SIDE_SLOTS));
    }

    /// Clamped again in `target()`: the screen may change after this call.
    pub fn set_panel_height(&mut self, h: f64) {
        self.panel_height = if h.is_finite() { h.max(0.0) } else { 0.0 };
        if let Some(n) = self.notch {
            self.panel_height = self.panel_height.min(n.screen.h * 0.6);
        }
    }

    pub fn target(&self) -> Option<(Rect, Layout)> {
        if !self.enabled || self.left + self.right == 0 {
            return None;
        }
        let n = self.notch?;
        let open = self.hover.expanded || self.shrink_at.is_some();
        Some(layout(&n, self.left, self.right, self.hover.expanded, open, self.panel_height.min(n.screen.h * 0.6)))
    }

    /// Expands or collapses; a collapse keeps the open frame for `SHRINK_MS`.
    pub fn set_expanded(&mut self, now_ms: u64, expanded: bool) {
        if self.hover.expanded != expanded {
            self.hover = Hover { expanded, since: None };
            self.shrink_at = (!expanded).then_some(now_ms + SHRINK_MS);
        }
    }

    /// Cursor close to the window (strip or open frame), so hover must be sampled fast.
    pub fn near(&self, x: f64, y: f64) -> bool {
        self.target().is_some_and(|(f, _)| Rect { x: f.x - NEAR, y: f.y - NEAR, w: f.w + 2.0 * NEAR, h: f.h + 2.0 * NEAR }.contains(x, y))
    }

    /// A hover delay or the closing motion is running.
    pub fn pending(&self) -> bool {
        self.hover.since.is_some() || self.shrink_at.is_some()
    }

    /// One cursor sample. Collapses at once when there is nothing to show.
    pub fn tick(&mut self, now_ms: u64, x: f64, y: f64) {
        match (self.target(), self.notch) {
            (Some((_, l)), Some(n)) => {
                let (over_strip, inside) = hit(&n, &l, x, y);
                if self.hover.step(now_ms, over_strip, inside) {
                    self.shrink_at = (!self.hover.expanded).then_some(now_ms + SHRINK_MS);
                }
            }
            _ => (self.hover, self.shrink_at) = (Hover::default(), None),
        }
        if self.shrink_at.is_some_and(|t| now_ms >= t) {
            self.shrink_at = None;
        }
    }
}

pub const LABEL: &str = "notch";

pub struct Shared(pub Arc<Mutex<State>>, pub Arc<Signal>);

/// Wakes the sampler, e.g. after the notch setting changed.
pub fn wake(app: &AppHandle) {
    if let Some(s) = app.try_state::<Shared>() {
        s.1.notify();
    }
}

#[tauri::command]
pub fn notch_set_slots(app: AppHandle, s: tauri::State<Shared>, left: u32, right: u32) -> Option<Layout> {
    let target = {
        let mut st = s.0.lock().unwrap();
        st.set_slots(left, right);
        st.target().map(|(_, l)| l)
    };
    refresh(&app, &s.0);
    target
}

#[tauri::command]
pub fn notch_set_panel_height(app: AppHandle, s: tauri::State<Shared>, height: f64) {
    s.0.lock().unwrap().set_panel_height(height);
    refresh(&app, &s.0);
}

fn refresh(app: &AppHandle, s: &Arc<Mutex<State>>) {
    #[cfg(target_os = "macos")]
    {
        let (h, s) = (app.clone(), s.clone());
        let _ = app.run_on_main_thread(move || mac::apply(&h, &s));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, s);
}

/// Manages the state (commands need it everywhere) and, on macOS, creates the window and
/// starts the cursor and screen polling.
pub fn start(app: &tauri::App, cfg: Arc<RwLock<AppConfig>>) -> tauri::Result<()> {
    let state = Arc::new(Mutex::new(State { enabled: cfg.read().unwrap().notch, ..Default::default() }));
    let signal = Arc::new(Signal::default());
    app.manage(Shared(state.clone(), signal.clone()));
    #[cfg(target_os = "macos")]
    mac::start(app, cfg, state, signal)?;
    #[cfg(not(target_os = "macos"))]
    let _ = signal;
    #[cfg(not(target_os = "macos"))]
    let _ = cfg;
    Ok(())
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSEvent, NSEventMask, NSMainMenuWindowLevel, NSScreen, NSWindow, NSWindowCollectionBehavior};
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use std::cell::RefCell;
    use std::ptr::NonNull;
    use std::time::Duration;
    use tauri::Emitter;

    const POLL: Duration = Duration::from_millis(50);
    /// Idle wake-up with the mouse monitors on; also when screens are re-read.
    const IDLE: Duration = Duration::from_secs(10);
    /// Idle sampling if the monitors could not be installed.
    const IDLE_UNMONITORED: Duration = Duration::from_millis(500);
    const OFF: Duration = Duration::from_secs(3600);
    const SCREEN_EVERY_MS: u64 = 10_000;

    thread_local! {
        /// Mouse-move monitors (main thread only), present while the notch setting is on.
        static MONITORS: RefCell<Vec<Retained<AnyObject>>> = const { RefCell::new(Vec::new()) };
    }

    /// What one tick found, for choosing the next sleep.
    struct Tick {
        enabled: bool,
        active: bool,
        monitored: bool,
    }

    fn rect(r: NSRect) -> Rect {
        Rect { x: r.origin.x, y: r.origin.y, w: r.size.width, h: r.size.height }
    }

    fn find_notch(mtm: MainThreadMarker) -> Option<Notch> {
        let screens = NSScreen::screens(mtm);
        (0..screens.count()).find_map(|i| {
            let sc = screens.objectAtIndex(i);
            notch_from(rect(sc.frame()), sc.safeAreaInsets().top, sc.auxiliaryTopLeftArea().size.width, sc.auxiliaryTopRightArea().size.width)
        })
    }

    pub fn start(app: &tauri::App, cfg: Arc<RwLock<AppConfig>>, state: Arc<Mutex<State>>, signal: Arc<Signal>) -> tauri::Result<()> {
        let w = tauri::WebviewWindowBuilder::new(app, LABEL, tauri::WebviewUrl::App("index.html?view=notch".into()))
            .title("roster notch")
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .focused(false)
            .focusable(false)
            .visible(false)
            .visible_on_all_workspaces(true)
            .accept_first_mouse(true)
            .skip_taskbar(true)
            .inner_size(1.0, 1.0)
            .build()?;
        // setup runs on the main thread.
        let mtm = MainThreadMarker::new().expect("setup runs on the main thread");
        let ns: &NSWindow = unsafe { &*(w.ns_window()? as *const NSWindow) };
        // Above the menu bar, or it draws under it.
        ns.setLevel(NSMainMenuWindowLevel + 3);
        ns.setHasShadow(false);
        ns.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        state.lock().unwrap().notch = find_notch(mtm);
        let app = app.handle().clone();
        std::thread::spawn(move || {
            let mut seen = signal.seen();
            let mut screens_at = crate::config::now_ms();
            loop {
                let now = crate::config::now_ms();
                let read_screens = now.saturating_sub(screens_at) >= SCREEN_EVERY_MS;
                if read_screens {
                    screens_at = now;
                }
                let (h, s, c, sig) = (app.clone(), state.clone(), cfg.clone(), signal.clone());
                let (tx, rx) = std::sync::mpsc::sync_channel(1);
                let _ = app.run_on_main_thread(move || {
                    let _ = tx.send(tick(&h, &s, &c, &sig, read_screens));
                });
                let wait = match rx.recv_timeout(Duration::from_secs(1)) {
                    Ok(Some(t)) if !t.enabled => OFF,
                    Ok(Some(t)) if t.active => {
                        std::thread::sleep(POLL);
                        seen = signal.seen();
                        continue;
                    }
                    Ok(Some(t)) if t.monitored => IDLE,
                    _ => IDLE_UNMONITORED,
                };
                seen = signal.wait(seen, wait);
            }
        });
        Ok(())
    }

    fn on_move(s: &Arc<Mutex<State>>, signal: &Signal) {
        let p = NSEvent::mouseLocation();
        if s.lock().unwrap().near(p.x, p.y) {
            signal.notify();
        }
    }

    /// Installs the monitors while the setting is on and removes them when it is off.
    fn set_monitors(on: bool, s: &Arc<Mutex<State>>, signal: &Arc<Signal>) -> bool {
        MONITORS.with_borrow_mut(|m| {
            if !on {
                for x in m.drain(..) {
                    // Main thread; each monitor is removed once.
                    unsafe { NSEvent::removeMonitor(&x) };
                }
                return false;
            }
            if m.is_empty() {
                let mask = NSEventMask::MouseMoved | NSEventMask::LeftMouseDragged;
                let (s1, g1) = (s.clone(), signal.clone());
                let global = RcBlock::new(move |_: NonNull<NSEvent>| on_move(&s1, &g1));
                let (s2, g2) = (s.clone(), signal.clone());
                let local = RcBlock::new(move |e: NonNull<NSEvent>| -> *mut NSEvent {
                    on_move(&s2, &g2);
                    e.as_ptr()
                });
                m.extend(NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global));
                // The handler returns the event unchanged, so our own windows behave as before.
                m.extend(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) });
            }
            !m.is_empty()
        })
    }

    fn tick(app: &AppHandle, s: &Arc<Mutex<State>>, cfg: &Arc<RwLock<AppConfig>>, signal: &Arc<Signal>, read_screens: bool) -> Option<Tick> {
        let mtm = MainThreadMarker::new()?;
        let enabled = cfg.read().unwrap().notch;
        let monitored = set_monitors(enabled, s, signal);
        let active;
        {
            let mut st = s.lock().unwrap();
            if read_screens && enabled {
                st.notch = find_notch(mtm);
            }
            st.enabled = enabled;
            let p = NSEvent::mouseLocation();
            st.tick(crate::config::now_ms(), p.x, p.y);
            // Debug cycling flips on its own clock, so it keeps the fast sampling.
            active = st.pending() || st.near(p.x, p.y) || (cfg!(debug_assertions) && std::env::var_os("ROSTER_NOTCH_CYCLE").is_some());
            // Debug builds only: keep the panel open, or open and close it every N ms, for
            // screenshots without moving the mouse.
            #[cfg(debug_assertions)]
            if st.target().is_some() {
                let now = crate::config::now_ms();
                if std::env::var_os("ROSTER_NOTCH_EXPAND").is_some() {
                    st.set_expanded(now, true);
                }
                if let Some(ms) = std::env::var("ROSTER_NOTCH_CYCLE").ok().and_then(|v| v.parse::<u64>().ok()).filter(|&ms| ms > 0) {
                    st.set_expanded(now, (now / ms) % 2 == 0);
                }
            }
        }
        apply(app, s);
        Some(Tick { enabled, active, monitored })
    }

    pub fn apply(app: &AppHandle, s: &Arc<Mutex<State>>) {
        let Some(w) = app.get_webview_window(LABEL) else { return };
        let target = {
            let mut st = s.lock().unwrap();
            let t = st.target();
            if t == st.applied {
                return;
            }
            st.applied = t;
            t
        };
        let Ok(ptr) = w.ns_window() else { return };
        // Main thread (callers go through run_on_main_thread); the window outlives this call.
        let ns: &NSWindow = unsafe { &*(ptr as *const NSWindow) };
        match target {
            None => ns.orderOut(None),
            Some((f, l)) => {
                ns.setFrame_display(NSRect::new(NSPoint::new(f.x, f.y), NSSize::new(f.w, f.h)), true);
                // Not makeKeyAndOrderFront: showing must never take focus.
                ns.orderFrontRegardless();
                let _ = app.emit_to(LABEL, EVENT, l);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made-up 1470x956 screen with a 180-wide notch and a 32-high menu bar.
    fn screen() -> Rect {
        Rect { x: 0.0, y: 0.0, w: 1470.0, h: 956.0 }
    }
    fn notch() -> Notch {
        notch_from(screen(), 32.0, 645.0, 645.0).unwrap()
    }

    #[test]
    fn notch_comes_from_the_aux_areas() {
        let n = notch();
        assert_eq!((n.left, n.right, n.bar), (645.0, 825.0, 32.0));
        assert_eq!(notch_from(screen(), 0.0, 0.0, 0.0), None);
        assert_eq!(notch_from(screen(), 24.0, 0.0, 0.0), None);
        assert_eq!(notch_from(screen(), 32.0, 900.0, 645.0), None, "areas overlap");
        let second = Rect { x: -1920.0, y: 200.0, w: 1470.0, h: 956.0 };
        let n = notch_from(second, 32.0, 645.0, 645.0).unwrap();
        assert_eq!((n.left, n.right), (-1275.0, -1095.0));
    }

    #[test]
    fn collapsed_window_is_the_strip() {
        let (f, l) = layout(&notch(), 2, 1, false, false, 300.0);
        assert_eq!(l.strip_width, 2.0 * SLOT_WIDTH + SIDE_PAD + 180.0 + SLOT_WIDTH + SIDE_PAD);
        assert_eq!(f, Rect { x: 645.0 - 2.0 * SLOT_WIDTH - SIDE_PAD, y: 956.0 - 32.0, w: l.strip_width, h: 32.0 });
        let center = (645.0 + 825.0) / 2.0;
        // x stays in open-frame coordinates, so nothing moves when the window changes.
        assert_eq!((l.frame_width, l.strip_x), (PANEL_WIDTH, f.x - (center - PANEL_WIDTH / 2.0)));
        assert_eq!((l.notch_x, l.notch_width, l.bar_height, l.panel_height), (645.0 - (center - 200.0), 180.0, 32.0, 300.0));
        let (f, l) = layout(&notch(), 0, 1, false, false, 0.0);
        assert_eq!((f.x, f.w), (645.0, 180.0 + SLOT_WIDTH + SIDE_PAD));
        assert_eq!(l.strip_x, l.notch_x);
    }

    #[test]
    fn open_frame_is_a_centered_panel() {
        let (f, l) = layout(&notch(), 2, 1, true, true, 300.0);
        let center = (645.0 + 825.0) / 2.0;
        assert_eq!((f.x, f.w), (center - 200.0, 400.0));
        assert_eq!((f.y, f.h), (956.0 - 332.0, 332.0));
        assert_eq!((l.frame_width, l.panel_x, l.panel_width, l.panel_height), (400.0, 0.0, 400.0, 300.0));
        assert_eq!(l.strip_x, 645.0 - 2.0 * SLOT_WIDTH - SIDE_PAD - f.x);
        assert_eq!(l.notch_x, 645.0 - f.x);
        // Collapsing keeps the same frame while the window shrinks later.
        let (f2, l2) = layout(&notch(), 2, 1, false, true, 300.0);
        assert_eq!((f2, l2.strip_x, l2.expanded), (f, l.strip_x, false));
    }

    #[test]
    fn hit_tests_strip_and_panel() {
        let n = notch();
        let (_, l) = layout(&n, 2, 1, true, true, 300.0);
        assert_eq!(hit(&n, &l, 700.0, 956.0), (true, true));
        assert_eq!(hit(&n, &l, 700.0, 800.0), (false, true));
        assert_eq!(hit(&n, &l, 600.0, 956.0), (true, true));
        assert_eq!(hit(&n, &l, 530.0, 940.0), (false, false), "beside the strip in the menu bar row");
        assert_eq!(hit(&n, &l, 700.0, 600.0), (false, false));
        let (_, l) = layout(&n, 2, 1, false, true, 300.0);
        assert_eq!(hit(&n, &l, 700.0, 800.0), (false, false), "closing: only the strip counts");
        assert_eq!(hit(&n, &l, 600.0, 956.0), (true, true));
    }

    #[test]
    fn hover_waits_before_expanding_and_collapsing() {
        let mut h = Hover::default();
        assert!(!h.step(0, true, true));
        assert!(!h.step(150, true, true));
        assert!(!h.step(160, false, false), "brushed past");
        assert!(!h.step(200, true, true));
        assert!(!h.step(390, true, true));
        assert!(h.step(400, true, true) && h.expanded);
        assert!(!h.step(450, false, true), "inside the panel stays open");
        assert!(!h.step(500, false, false));
        assert!(!h.step(600, false, true), "came back");
        assert!(!h.step(700, false, false));
        assert!(!h.step(999, false, false));
        assert!(h.step(1000, false, false) && !h.expanded);
    }

    #[test]
    fn state_hides_without_slots_notch_or_setting() {
        let mut s = State { enabled: true, notch: Some(notch()), ..Default::default() };
        assert!(s.target().is_none());
        s.set_slots(9, 1);
        assert_eq!((s.left, s.right), (3, 1));
        assert!(s.target().is_some());
        s.enabled = false;
        assert!(s.target().is_none());
        s.enabled = true;
        s.notch = None;
        assert!(s.target().is_none());
    }

    #[test]
    fn panel_height_is_capped_at_60_percent() {
        let mut s = State::default();
        s.set_panel_height(5000.0);
        s.notch = Some(notch());
        s.set_panel_height(5000.0);
        assert_eq!(s.panel_height, 956.0 * 0.6);
        s.set_panel_height(f64::NAN);
        assert_eq!(s.panel_height, 0.0);
        s.set_panel_height(-4.0);
        assert_eq!(s.panel_height, 0.0);
    }

    #[test]
    fn tick_expands_over_the_strip_and_collapses_when_hidden() {
        let mut s = State { enabled: true, notch: Some(notch()), ..Default::default() };
        s.set_slots(2, 1);
        s.tick(0, 700.0, 950.0);
        s.tick(250, 700.0, 950.0);
        assert!(s.hover.expanded);
        assert_eq!(s.target().unwrap().1.expanded, true);
        s.set_slots(0, 0);
        s.tick(260, 700.0, 950.0);
        assert!(!s.hover.expanded);
        assert_eq!(s.shrink_at, None);
    }

    #[test]
    fn window_shrinks_after_the_closing_motion() {
        let mut s = State { enabled: true, notch: Some(notch()), ..Default::default() };
        s.set_slots(2, 1);
        s.set_panel_height(300.0);
        s.set_expanded(0, true);
        let open = s.target().unwrap().0;
        assert_eq!(open.h, 332.0);
        s.tick(1000, 100.0, 100.0);
        s.tick(1300, 100.0, 100.0);
        let (f, l) = s.target().unwrap();
        assert!(!l.expanded, "the front end hears about the collapse at once");
        assert_eq!(f, open, "but the window keeps the open frame");
        s.tick(1300 + SHRINK_MS - 1, 100.0, 100.0);
        assert_eq!(s.target().unwrap().0, open);
        s.tick(1300 + SHRINK_MS, 100.0, 100.0);
        assert_eq!(s.target().unwrap().0.h, 32.0);
    }

    #[test]
    fn fast_sampling_only_near_the_window_or_while_timing() {
        let mut s = State { enabled: true, notch: Some(notch()), ..Default::default() };
        s.set_slots(2, 1);
        s.set_panel_height(300.0);
        assert!(s.near(700.0, 956.0), "on the strip");
        assert!(s.near(700.0, 956.0 - 32.0 - NEAR + 1.0), "just below it");
        assert!(!s.near(700.0, 800.0), "where the closed panel would be");
        assert!(!s.near(100.0, 500.0));
        assert!(!s.pending());
        s.tick(0, 700.0, 950.0);
        assert!(s.pending(), "expand delay running");
        s.tick(250, 700.0, 950.0);
        assert!(s.hover.expanded && !s.pending());
        assert!(s.near(700.0, 800.0), "open panel counts");
        s.tick(300, 100.0, 100.0);
        assert!(s.pending(), "collapse delay running");
        s.tick(700, 100.0, 100.0);
        assert!(!s.hover.expanded && s.pending(), "closing motion");
        s.tick(700 + SHRINK_MS, 100.0, 100.0);
        assert!(!s.pending());
        s.enabled = false;
        assert!(!s.near(700.0, 956.0), "setting off");
    }

    #[test]
    fn expanding_while_closing_keeps_the_open_frame() {
        let mut s = State { enabled: true, notch: Some(notch()), ..Default::default() };
        s.set_slots(2, 1);
        s.set_panel_height(300.0);
        s.set_expanded(0, true);
        let open = s.target().unwrap().0;
        s.set_expanded(100, false);
        s.set_expanded(150, true);
        assert_eq!(s.shrink_at, None);
        s.tick(150 + SHRINK_MS, 700.0, 950.0);
        assert_eq!(s.target().unwrap(), layout(&notch(), 2, 1, true, true, 300.0));
        assert_eq!(s.target().unwrap().0, open);
    }
}
