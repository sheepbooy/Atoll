use std::process::Command;
use std::time::Duration;

use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewWindow};

use super::ScreenGeometry;
use crate::{
    collapsed_band_height, collapsed_corner_radius, lock_state, AppState, HomeWindowBounds,
    NotchMetrics, EXPANDED_WINDOW_HEIGHT, FALLBACK_NOTCH_CORNER_RADIUS, FALLBACK_NOTCH_HEIGHT,
    FALLBACK_NOTCH_WIDTH, NOTCH_WIDTH_SLOP,
};

mod panel_store {
    use std::sync::atomic::{AtomicPtr, Ordering};

    static PANEL: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
    static TAURI_WINDOW: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());

    pub fn set(ptr: *mut std::ffi::c_void) {
        PANEL.store(ptr, Ordering::Release);
    }

    pub fn get_raw() -> *mut std::ffi::c_void {
        PANEL.load(Ordering::Acquire)
    }

    pub fn set_tauri(ptr: *mut std::ffi::c_void) {
        TAURI_WINDOW.store(ptr, Ordering::Release);
    }

    pub fn get_tauri() -> *mut std::ffi::c_void {
        TAURI_WINDOW.load(Ordering::Acquire)
    }
}

/// Keep Chinese IME candidate windows above the island NSPanel.
/// The island sits at NSMainMenuWindowLevel+3 so it can cover the menu bar;
/// IMK/TSM candidate UI is usually lower (or the same level) and gets covered
/// unless we tell the input method to draw at pop-up-menu level.
mod ime_overlay {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};

    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Imp, NSObject, Sel};
    use objc2::{define_class, msg_send, ClassType};
    use objc2_app_kit::{NSMainMenuWindowLevel, NSPopUpMenuWindowLevel};
    use objc2_foundation::NSString;
    use tauri::WebviewWindow;

    use super::panel_store;

    static IME_ACTIVE: AtomicBool = AtomicBool::new(false);

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "AtollImeWindowObserver"]
        struct AtollImeWindowObserver;

        impl AtollImeWindowObserver {
            #[unsafe(method(atollImeWindowDidChange:))]
            fn atoll_ime_window_did_change(&self, _notification: Option<&AnyObject>) {
                apply_tsm_window_level();
                if IME_ACTIVE.load(Ordering::SeqCst) {
                    raise_in_process_ime_windows();
                }
            }
        }
    );

    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        fn TSMGetActiveDocument() -> *mut c_void;
        fn TSMSetDocumentProperty(
            doc: *mut c_void,
            property_tag: u32,
            size: u32,
            data: *const c_void,
        ) -> i32;
    }

    /// FourCharCode `'wlev'` — TSM document property for the candidate window level.
    const TSM_DOCUMENT_WINDOW_LEVEL_TAG: u32 = u32::from_be_bytes(*b"wlev");

    pub fn island_window_level() -> isize {
        NSMainMenuWindowLevel + 3
    }

    pub fn ime_window_level() -> isize {
        NSPopUpMenuWindowLevel
    }

    pub fn should_order_island_front() -> bool {
        !IME_ACTIVE.load(Ordering::SeqCst)
    }

    /// True when `window` is the island panel or the leftover Tauri NSWindow.
    pub fn is_island_owned_window(window: usize, panel: usize, tauri_window: usize) -> bool {
        window == 0 || window == panel || (tauri_window != 0 && window == tauri_window)
    }

    pub fn set_ime_active(window: &WebviewWindow, active: bool) {
        IME_ACTIVE.store(active, Ordering::SeqCst);
        if !active {
            return;
        }
        let window = window.clone();
        let _ = window.run_on_main_thread(|| {
            apply_tsm_window_level();
            raise_in_process_ime_windows();
        });
    }

    pub fn install_observer() {
        static OBSERVER: OnceLock<Retained<AtollImeWindowObserver>> = OnceLock::new();
        OBSERVER.get_or_init(|| unsafe {
            let observer: Retained<AtollImeWindowObserver> =
                msg_send![AtollImeWindowObserver::class(), new];
            let Some(center_class) = AnyClass::get(c"NSNotificationCenter") else {
                return observer;
            };
            let center: *mut AnyObject = msg_send![center_class, defaultCenter];
            if center.is_null() {
                return observer;
            }
            let selector = objc2::sel!(atollImeWindowDidChange:);
            for name in [
                "NSWindowDidBecomeKeyNotification",
                "NSWindowDidChangeOcclusionStateNotification",
                "NSWindowDidOrderOnScreenNotification",
            ] {
                let ns_name = NSString::from_str(name);
                let _: () = msg_send![
                    center,
                    addObserver: &*observer,
                    selector: selector,
                    name: &*ns_name,
                    object: std::ptr::null_mut::<AnyObject>()
                ];
            }
            observer
        });
    }

    pub fn patch_view_tree(view: *mut AnyObject) {
        unsafe { patch_view_tree_ime_level(view) };
    }

    fn apply_tsm_window_level() {
        unsafe {
            let doc = TSMGetActiveDocument();
            if doc.is_null() {
                return;
            }
            let level = ime_window_level() as i32;
            let _ = TSMSetDocumentProperty(
                doc,
                TSM_DOCUMENT_WINDOW_LEVEL_TAG,
                std::mem::size_of::<i32>() as u32,
                (&level as *const i32).cast::<c_void>(),
            );
        }
    }

    fn raise_in_process_ime_windows() {
        unsafe {
            let Some(app_class) = AnyClass::get(c"NSApplication") else {
                return;
            };
            let app: *mut AnyObject = msg_send![app_class, sharedApplication];
            if app.is_null() {
                return;
            }
            let windows: *mut AnyObject = msg_send![app, windows];
            if windows.is_null() {
                return;
            }
            let count: usize = msg_send![windows, count];
            let panel = panel_store::get_raw();
            let tauri = panel_store::get_tauri();
            let ime_level = ime_window_level();
            for index in 0..count {
                let window: *mut AnyObject = msg_send![windows, objectAtIndex: index];
                if is_island_owned_window(window as usize, panel as usize, tauri as usize) {
                    continue;
                }
                let current: isize = msg_send![window, level];
                if current < ime_level {
                    let _: () = msg_send![window, setLevel: ime_level];
                }
            }
        }
    }

    fn class_is_generic_appkit(class: &AnyClass) -> bool {
        matches!(
            class.name().to_str().unwrap_or(""),
            "NSView" | "NSWindow" | "NSPanel" | "NSControl" | "NSResponder"
        )
    }

    unsafe fn patch_view_tree_ime_level(view: *mut AnyObject) {
        if view.is_null() {
            return;
        }
        let class = (*view).class();
        if !class_is_generic_appkit(class) {
            patch_imk_window_level(class);
        }
        let subviews: *mut AnyObject = msg_send![view, subviews];
        if subviews.is_null() {
            return;
        }
        let count: usize = msg_send![subviews, count];
        for index in 0..count {
            let subview: *mut AnyObject = msg_send![subviews, objectAtIndex: index];
            patch_view_tree_ime_level(subview);
        }
    }

    unsafe fn patch_imk_window_level(class: &AnyClass) {
        static PATCHED: Mutex<Vec<usize>> = Mutex::new(Vec::new());
        let key = class as *const AnyClass as usize;
        {
            let mut patched = PATCHED.lock().unwrap_or_else(|error| error.into_inner());
            if patched.contains(&key) {
                return;
            }
            patched.push(key);
        }

        extern "C-unwind" fn ime_window_level_imp(_view: *mut AnyObject, _sel: Sel) -> isize {
            NSPopUpMenuWindowLevel
        }

        let selector = objc2::sel!(windowLevel);
        let types = if let Some(method) = class.instance_method(selector) {
            objc2::ffi::method_getTypeEncoding(method)
        } else {
            c"q@:".as_ptr()
        };
        let implementation: Imp = std::mem::transmute(
            ime_window_level_imp as extern "C-unwind" fn(*mut AnyObject, Sel) -> isize,
        );
        let cls = class as *const AnyClass as *mut AnyClass;
        if !objc2::ffi::class_addMethod(cls, selector, implementation, types).as_bool() {
            objc2::ffi::class_replaceMethod(cls, selector, implementation, types);
        }
    }
}

fn ensure_island_panel_visible() {
    unsafe {
        let panel_ptr = panel_store::get_raw();
        if panel_ptr.is_null() {
            return;
        }
        let panel = panel_ptr as *mut objc2::runtime::AnyObject;
        let level = ime_overlay::island_window_level();
        let _: () = objc2::msg_send![panel, setLevel: level];
        if ime_overlay::should_order_island_front() {
            let _: () = objc2::msg_send![panel, orderFrontRegardless];
        }
    }
}

fn is_main_thread() -> bool {
    unsafe {
        let Some(thread_class) = objc2::runtime::AnyClass::get(c"NSThread") else {
            return false;
        };
        let is_main: objc2::runtime::Bool = objc2::msg_send![thread_class, isMainThread];
        is_main.as_bool()
    }
}

fn has_camera_housing(frame_width: f64, aux_left_width: f64, aux_right_width: f64) -> bool {
    aux_left_width > 0.0
        && aux_right_width > 0.0
        && aux_left_width + aux_right_width < frame_width - 1.0
}

/// True when ATOLL_DEBUG_NOTCH is set — gates verbose notch/window-frame
/// diagnostics on stderr.
pub fn notch_debug_enabled() -> bool {
    std::env::var("ATOLL_DEBUG_NOTCH")
        .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Notch width in logical points: auxiliary-area gap + cover slop. The flat
/// fallback applies only when the auxiliary areas are unreadable — flooring a
/// real measurement would visibly widen the capsule past narrower housings.
fn notch_logical_width(
    frame_width: f64,
    aux_left_width: f64,
    aux_right_width: f64,
    fallback: f64,
) -> f64 {
    if aux_left_width > 0.0 && aux_right_width > 0.0 {
        (frame_width - aux_left_width - aux_right_width + NOTCH_WIDTH_SLOP).ceil()
    } else {
        fallback
    }
}

fn with_nsscreen_for_monitor<R>(
    window: &tauri::WebviewWindow,
    monitor_name: Option<&str>,
    monitor_x: f64,
    monitor_width: f64,
    inspect: impl FnOnce(&objc2_app_kit::NSScreen) -> R,
) -> Option<R> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSScreen, NSWindow};

    if let Some(main_thread_marker) = MainThreadMarker::new() {
        let screens = NSScreen::screens(main_thread_marker);
        // 1) Match by display name — scale-independent, so it stays correct on
        //    mixed-DPI arrangements where tao's rescaled logical geometry
        //    disagrees with NSScreen points.
        if let Some(name) = monitor_name.filter(|name| !name.is_empty()) {
            if let Some(screen) = screens
                .iter()
                .find(|screen| screen.localizedName().to_string() == name)
            {
                return Some(inspect(&screen));
            }
        }
        // 2) Fall back to a geometry match (logical points on both sides).
        if let Some(screen) = screens.iter().find(|screen| {
            let frame = screen.frame();
            (frame.origin.x - monitor_x).abs() < 1.0
                && (frame.size.width - monitor_width).abs() < 1.0
        }) {
            return Some(inspect(&screen));
        }
        // The match failed. A silent miss here degrades every notched display
        // to "no notch" (capsule centered under the housing), so dump the
        // candidates when debugging and warn unconditionally.
        if notch_debug_enabled() {
            for screen in screens.iter() {
                let frame = screen.frame();
                eprintln!(
                    "[Atoll] notch screen candidate: name={:?} frame=({},{},{},{})",
                    screen.localizedName().to_string(),
                    frame.origin.x,
                    frame.origin.y,
                    frame.size.width,
                    frame.size.height
                );
            }
        }
        eprintln!(
            "[Atoll] warning: no NSScreen match for monitor name={monitor_name:?} x={monitor_x} width={monitor_width}; falling back to the island window's screen"
        );
    }

    let ns_window = window.ns_window().ok()?;
    if ns_window.is_null() {
        return None;
    }

    unsafe {
        let ns_window = &*(ns_window.cast::<NSWindow>());
        ns_window.screen().map(|screen| inspect(&screen))
    }
}

pub fn detect_notch_metrics(
    window: &tauri::WebviewWindow,
    monitor_name: Option<&str>,
    monitor_x: f64,
    monitor_width: f64,
) -> NotchMetrics {
    let metrics =
        with_nsscreen_for_monitor(window, monitor_name, monitor_x, monitor_width, |screen| {
            let safe_top = screen.safeAreaInsets().top;
            let frame = screen.frame();
            let aux_left_width = screen.auxiliaryTopLeftArea().size.width;
            let aux_right_width = screen.auxiliaryTopRightArea().size.width;
            let has_housing = has_camera_housing(frame.size.width, aux_left_width, aux_right_width);

            if safe_top <= 0.0 && !has_housing {
                return NotchMetrics::default();
            }

            NotchMetrics {
                has_notch: true,
                width: notch_logical_width(
                    frame.size.width,
                    aux_left_width,
                    aux_right_width,
                    FALLBACK_NOTCH_WIDTH,
                ),
                height: if safe_top > 0.0 {
                    safe_top.ceil()
                } else {
                    FALLBACK_NOTCH_HEIGHT
                },
                left_area_width: aux_left_width,
                right_area_width: aux_right_width,
                corner_radius: FALLBACK_NOTCH_CORNER_RADIUS,
            }
        });
    match metrics {
        Some(metrics) => {
            if notch_debug_enabled() {
                eprintln!(
                    "[Atoll] notch metrics for monitor {monitor_name:?} (x={monitor_x} width={monitor_width}): {metrics:?}"
                );
            }
            metrics
        }
        None => {
            eprintln!(
                "[Atoll] warning: notch detection failed entirely (no NSScreen available); assuming no notch"
            );
            NotchMetrics::default()
        }
    }
}

mod display_change {
    //! Re-derive the notch metrics when macOS rearranges displays (plug /
    //! unplug / resolution change — NSApplicationDidChangeScreenParameters).
    //! The fresh metrics are stored and mirrored to the webview, which then
    //! re-snaps the collapsed island onto the new geometry.

    use std::sync::OnceLock;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, NSObject};
    use objc2::{define_class, msg_send, ClassType};
    use objc2_foundation::NSString;
    use tauri::AppHandle;

    use super::handle_screen_parameters_changed;

    pub(super) static DISPLAY_CHANGE_APP: OnceLock<AppHandle> = OnceLock::new();

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "AtollDisplayChangeObserver"]
        struct AtollDisplayChangeObserver;

        impl AtollDisplayChangeObserver {
            #[unsafe(method(atollDisplayDidChange:))]
            fn atoll_display_did_change(&self, _notification: Option<&AnyObject>) {
                handle_screen_parameters_changed();
            }
        }
    );

    pub fn install(app: AppHandle) {
        static OBSERVER: OnceLock<Retained<AtollDisplayChangeObserver>> = OnceLock::new();
        let observer = OBSERVER.get_or_init(|| unsafe {
            let observer: Retained<AtollDisplayChangeObserver> =
                msg_send![AtollDisplayChangeObserver::class(), new];
            let Some(center_class) = AnyClass::get(c"NSNotificationCenter") else {
                return observer;
            };
            let center: *mut AnyObject = msg_send![center_class, defaultCenter];
            if center.is_null() {
                return observer;
            }
            let selector = objc2::sel!(atollDisplayDidChange:);
            let ns_name = NSString::from_str("NSApplicationDidChangeScreenParametersNotification");
            let _: () = msg_send![
                center,
                addObserver: &*observer,
                selector: selector,
                name: &*ns_name,
                object: std::ptr::null_mut::<AnyObject>()
            ];
            observer
        });
        let _ = DISPLAY_CHANGE_APP.set(app);
        let _ = observer;
    }
}

/// Watch for display rearrangements and keep the notch metrics current.
/// No-op after the first call.
pub fn start_display_change_monitor(app: AppHandle) {
    display_change::install(app);
}

/// NSApplicationDidChangeScreenParametersNotification fires on the main
/// thread. Re-detect the notch for the island's monitor; when the metrics
/// changed, persist them and tell the webview (which re-snaps the island).
fn handle_screen_parameters_changed() {
    let Some(app) = display_change::DISPLAY_CHANGE_APP.get() else {
        return;
    };
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let state = app.state::<AppState>();
    let preferred = lock_state(&state.preferred_monitor).clone();
    let Some(monitor) = crate::window::resolve_island_monitor(&window, preferred.as_deref()) else {
        return;
    };
    let scale_factor = monitor.scale_factor();
    let position = monitor.position().to_logical::<f64>(scale_factor);
    let size = monitor.size().to_logical::<f64>(scale_factor);
    let notch = detect_notch_metrics(
        &window,
        monitor.name().map(String::as_str),
        position.x,
        size.width,
    );
    if *lock_state(&state.notch_metrics) == notch {
        return;
    }
    *lock_state(&state.notch_metrics) = notch;
    eprintln!("[Atoll] display change: notch metrics now {notch:?}");
    let _ = app.emit("notch-metrics-changed", notch);
}
pub fn set_island_cursor_events_ignored(window: &tauri::WebviewWindow, ignore: bool) {
    apply_island_cursor_events(window, ignore, None);
}

/// Like [`set_island_cursor_events_ignored`], but the toggle is skipped when
/// `presentation_generation` has moved past `generation` by the time the
/// main-thread block actually runs. Without this, a finished (but not yet
/// finalized) collapse animation can re-enable click pass-through after a
/// newer expand animation already accepted clicks — leaving an expanded
/// island that ignores every pointer event until the next cycle.
pub fn set_island_cursor_events_ignored_if_current(
    window: &tauri::WebviewWindow,
    ignore: bool,
    presentation_generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    generation: u64,
) {
    apply_island_cursor_events(window, ignore, Some((presentation_generation, generation)));
}

fn apply_island_cursor_events(
    window: &tauri::WebviewWindow,
    ignore: bool,
    generation_guard: Option<(std::sync::Arc<std::sync::atomic::AtomicU64>, u64)>,
) {
    let panel_ptr = panel_store::get_raw();
    if !panel_ptr.is_null() {
        // setIgnoresMouseEvents: MUST run on the main thread.
        // animate_island_window_mode calls us from a tokio worker,
        // so dispatch via run_on_main_thread.
        let ptr_val = panel_ptr as usize;
        let _ = window.run_on_main_thread(move || unsafe {
            if let Some((generation, expected)) = &generation_guard {
                if generation.load(std::sync::atomic::Ordering::SeqCst) != *expected {
                    return;
                }
            }
            use objc2::runtime::{AnyObject, Bool};
            let ptr = ptr_val as *mut AnyObject;
            let val = if ignore { Bool::YES } else { Bool::NO };
            let _: () = objc2::msg_send![ptr, setIgnoresMouseEvents: val];
            // Non-activating NSPanels do not deliver mouse-moved events to
            // the WKWebView until the panel becomes key (first click). Enable
            // mouse-moved delivery while expanded so CSS :hover works on hover.
            let moved = if ignore { Bool::NO } else { Bool::YES };
            let _: () = objc2::msg_send![ptr, setAcceptsMouseMovedEvents: moved];
        });
        return;
    }
    if generation_guard
        .as_ref()
        .is_some_and(|(generation, expected)| {
            generation.load(std::sync::atomic::Ordering::SeqCst) != *expected
        })
    {
        return;
    }
    let _ = window.set_ignore_cursor_events(ignore);
}

static LAST_HAS_SHADOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

unsafe fn invalidate_window_shadow(window: &objc2_app_kit::NSWindow) {
    let ptr: *const objc2_app_kit::NSWindow = window;
    let _: () = objc2::msg_send![ptr, invalidateShadow];
}

pub fn refresh_island_window_shadow(window: &WebviewWindow, expanded: bool) {
    let probe = window.clone();
    let _ = window.run_on_main_thread(move || unsafe {
        use objc2_app_kit::NSWindow;
        let panel_ptr = panel_store::get_raw();
        let target: *const NSWindow = if !panel_ptr.is_null() {
            panel_ptr as *const NSWindow
        } else {
            let Ok(ns_ptr) = probe.ns_window() else {
                return;
            };
            if ns_ptr.is_null() {
                return;
            }
            ns_ptr.cast::<NSWindow>()
        };
        let target = &*target;
        LAST_HAS_SHADOW.store(expanded, std::sync::atomic::Ordering::Relaxed);
        target.setHasShadow(expanded);
        if expanded {
            invalidate_window_shadow(target);
        }
    });
}

pub fn set_island_window_frame_now(
    window: &tauri::WebviewWindow,
    position: LogicalPosition<f64>,
    size: LogicalSize<f64>,
    _scale_factor: f64,
    home: HomeWindowBounds,
    corner_reference_height: Option<f64>,
) -> tauri::Result<()> {
    use objc2_app_kit::NSWindow;

    let Some(screen_geometry) = home.screen_geometry else {
        window.set_size(size)?;
        return window.set_position(position);
    };
    let ns_window = window.ns_window()?;
    if ns_window.is_null() {
        return Ok(());
    }

    let logical_size = size;
    let origin_y = appkit_window_origin_y(
        screen_geometry.origin_y,
        screen_geometry.height,
        logical_size.height,
        position.y,
        home.monitor_top_y,
    );

    unsafe {
        let ns_window = &*(ns_window.cast::<NSWindow>());
        let mut frame = ns_window.frame();
        frame.origin.x = position.x;
        frame.origin.y = origin_y;
        frame.size.width = logical_size.width;
        frame.size.height = logical_size.height;

        let collapsed_height = collapsed_band_height(&home.notch);
        let reference_height = corner_reference_height.unwrap_or(EXPANDED_WINDOW_HEIGHT);
        let corner_radius = crate::island_corner_radius(
            logical_size.height,
            collapsed_height,
            reference_height,
            collapsed_corner_radius(&home.notch),
        );

        let should_have_shadow = logical_size.height > collapsed_height + 24.0;
        let shadow_changed = LAST_HAS_SHADOW
            .swap(should_have_shadow, std::sync::atomic::Ordering::Relaxed)
            != should_have_shadow;

        let panel_ptr = panel_store::get_raw();
        with_disabled_ca_actions(|| {
            if !panel_ptr.is_null() {
                // Keep the hidden Tauri NSWindow geometry in sync for hit-testing
                // without scheduling a redundant display pass on its empty contentView.
                ns_window.setFrame_display(frame, false);
                let panel = &*(panel_ptr as *const NSWindow);
                panel.setFrame_display(frame, true);
                apply_content_view_corner_mask(panel, corner_radius);
                if shadow_changed {
                    panel.setHasShadow(should_have_shadow);
                    if should_have_shadow {
                        invalidate_window_shadow(panel);
                    }
                }
            } else {
                ns_window.setFrame_display(frame, true);
                apply_content_view_corner_mask(ns_window, corner_radius);
                if shadow_changed {
                    ns_window.setHasShadow(should_have_shadow);
                    if should_have_shadow {
                        invalidate_window_shadow(ns_window);
                    }
                }
            }
        });
    }

    Ok(())
}

#[allow(dead_code)]
pub fn set_island_window_frame(
    window: &tauri::WebviewWindow,
    position: LogicalPosition<f64>,
    size: LogicalSize<f64>,
    scale_factor: f64,
    home: Option<HomeWindowBounds>,
) -> tauri::Result<()> {
    let Some(home) = home else {
        window.set_size(size)?;
        return window.set_position(position);
    };

    let frame_window = window.clone();
    window.run_on_main_thread(move || {
        let _ =
            set_island_window_frame_now(&frame_window, position, size, scale_factor, home, None);
    })?;

    Ok(())
}

/// Animation frame interval derived from the display the island currently
/// sits on (ProMotion panels report 120). Falls back to 60 Hz when the screen
/// cannot be resolved, and clamps to a sane range so a misbehaving display
/// cannot starve the animation thread.
pub fn display_animation_frame_interval(window: &tauri::WebviewWindow) -> Duration {
    const FALLBACK_FPS: i64 = 60;
    let (fps_tx, fps_rx) = std::sync::mpsc::sync_channel::<i64>(1);
    let probe_window = window.clone();
    let dispatched = window.run_on_main_thread(move || {
        let fps = unsafe {
            let Ok(ns_window_ptr) = probe_window.ns_window() else {
                return;
            };
            if ns_window_ptr.is_null() {
                return;
            }
            use objc2_app_kit::NSWindow;
            let ns_window = &*(ns_window_ptr.cast::<NSWindow>());
            match ns_window.screen() {
                Some(screen) => screen.maximumFramesPerSecond() as i64,
                None => FALLBACK_FPS,
            }
        };
        let _ = fps_tx.send(fps);
    });
    if dispatched.is_err() {
        return Duration::from_secs_f64(1.0 / FALLBACK_FPS as f64);
    }
    let fps = fps_rx
        .recv_timeout(Duration::from_millis(250))
        .unwrap_or(FALLBACK_FPS)
        .clamp(30, 240);
    Duration::from_secs_f64(1.0 / fps as f64)
}

/// True when the user enabled "Reduce motion" in Accessibility settings.
/// `NSWorkspace.accessibilityDisplayShouldReduceMotion` is a category method
/// not exposed by the objc2-app-kit features we enable, so send it directly.
pub fn prefers_reduced_motion() -> bool {
    unsafe {
        let Some(ws_class) = objc2::runtime::AnyClass::get(c"NSWorkspace") else {
            return false;
        };
        let workspace: *mut objc2::runtime::AnyObject = objc2::msg_send![ws_class, sharedWorkspace];
        if workspace.is_null() {
            return false;
        }
        let reduce: objc2::runtime::Bool =
            objc2::msg_send![workspace, accessibilityDisplayShouldReduceMotion];
        reduce.as_bool()
    }
}

fn appkit_window_origin_y(
    screen_origin_y: f64,
    screen_height: f64,
    window_height: f64,
    desired_top_y: f64,
    monitor_top_y: f64,
) -> f64 {
    screen_origin_y + screen_height - (desired_top_y - monitor_top_y) - window_height
}

pub fn apply_island_window_style(window: &tauri::WebviewWindow) {
    use objc2_app_kit::{NSColor, NSWindow, NSWindowAnimationBehavior, NSWindowCollectionBehavior};

    let Ok(ns_window) = window.ns_window() else {
        return;
    };
    if ns_window.is_null() {
        return;
    }

    unsafe {
        let ns_window = &*(ns_window.cast::<NSWindow>());
        promote_to_floating_panel(ns_window);
        eprintln!("[Atoll] step: promote_to_floating_panel done");
        apply_macos_unconstrained_window_class(ns_window);
        eprintln!("[Atoll] step: unconstrained_window_class done");
        apply_accepts_first_mouse(ns_window);
        eprintln!("[Atoll] step: accepts_first_mouse done");
        let clear = NSColor::clearColor();
        ns_window.setOpaque(false);
        ns_window.setBackgroundColor(Some(&clear));
        ns_window.setHasShadow(false);
        ns_window.setMovable(false);
        ns_window.setMovableByWindowBackground(false);
        ns_window.setCanHide(false);
        ns_window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        ns_window.setAllowsToolTipsWhenApplicationIsInactive(true);
        ns_window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        ns_window.setLevel(ime_overlay::island_window_level());
        eprintln!("[Atoll] step: window properties set");

        // Corner mask goes on the panel (where the WKWebView lives)
        // if it exists, otherwise on the Tauri window as fallback. The
        // placeholder radius is replaced with the notch-calibrated value as
        // soon as the first frame application runs.
        let panel_ptr = panel_store::get_raw();
        LAST_HAS_SHADOW.store(false, std::sync::atomic::Ordering::Relaxed);
        if !panel_ptr.is_null() {
            let panel = &*(panel_ptr as *const NSWindow);
            panel.setHasShadow(false);
            apply_content_view_corner_mask(panel, FALLBACK_NOTCH_CORNER_RADIUS);
        } else {
            apply_content_view_corner_mask(ns_window, FALLBACK_NOTCH_CORNER_RADIUS);
        }
        eprintln!("[Atoll] step: apply_macos_island_window_style complete");
    }
}

pub fn set_ime_active(window: &WebviewWindow, active: bool) {
    ime_overlay::set_ime_active(window, active);
}

/// Create a real NSPanel (properly initialised as a floating panel that
/// renders above the macOS menu bar), then move the WKWebView from the
/// Tauri window into this panel.  The Tauri window keeps an empty
/// contentView so tao's internal bookkeeping doesn't crash, and all
/// frame / mouse-event updates target the panel via `panel_store`.
fn promote_to_floating_panel(ns_window: &objc2_app_kit::NSWindow) {
    use std::sync::OnceLock;

    use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
    use objc2::sel;
    use objc2_app_kit::{
        NSColor, NSScreen, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
    };
    use objc2_foundation::NSRect;

    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| unsafe {
        let panel_cls = AnyClass::get(c"NSPanel").expect("NSPanel class");
        let frame = ns_window.frame();

        let raw: *mut AnyObject = objc2::msg_send![panel_cls, alloc];
        let style_bits: usize = NSWindowStyleMask::Borderless.0 as usize | (1usize << 7);
        let raw: *mut AnyObject = objc2::msg_send![
            raw,
            initWithContentRect: frame,
            styleMask: style_bits,
            backing: 2usize,
            defer: Bool::NO
        ];
        assert!(!raw.is_null(), "NSPanel init failed");

        let _: () = objc2::msg_send![raw, setFloatingPanel: Bool::YES];
        let _: () = objc2::msg_send![raw, setHidesOnDeactivate: Bool::NO];
        let _: () = objc2::msg_send![raw, setOpaque: Bool::NO];
        let clear = NSColor::clearColor();
        let _: () = objc2::msg_send![raw, setBackgroundColor: &*clear];
        let _: () = objc2::msg_send![raw, setHasShadow: Bool::NO];
        let _: () = objc2::msg_send![raw, setMovable: Bool::NO];
        let _: () = objc2::msg_send![raw, setLevel: ime_overlay::island_window_level()];
        let _: () = objc2::msg_send![raw, setCollectionBehavior:
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::IgnoresCycle
        ];

        // Patch NSPanel's constrainFrameRect:toScreen: so the panel
        // is never clamped below the menu bar.
        extern "C-unwind" fn unconstrained_panel(
            _w: *mut NSWindow,
            _s: Sel,
            f: NSRect,
            _scr: *mut NSScreen,
        ) -> NSRect {
            f
        }
        let panel_class = (&*raw).class();
        let constrain_sel = sel!(constrainFrameRect:toScreen:);
        if let Some(m) = panel_class.instance_method(constrain_sel) {
            let imp: Imp = std::mem::transmute(
                unconstrained_panel
                    as extern "C-unwind" fn(*mut NSWindow, Sel, NSRect, *mut NSScreen) -> NSRect,
            );
            objc2::ffi::class_replaceMethod(
                panel_class as *const AnyClass as *mut AnyClass,
                constrain_sel,
                imp,
                objc2::ffi::method_getTypeEncoding(m),
            );
        }

        // A borderless non-activating NSPanel reports canBecomeKeyWindow == NO
        // by default, which silently swallows makeKeyAndOrderFront and leaves
        // the WKWebView unable to receive keyboard input. Force it to YES so
        // approval shortcuts work whenever we explicitly request focus.
        extern "C-unwind" fn always_yes(_w: *mut NSWindow, _s: Sel) -> Bool {
            Bool::YES
        }
        for key_sel in [sel!(canBecomeKeyWindow), sel!(canBecomeMainWindow)] {
            if let Some(m) = panel_class.instance_method(key_sel) {
                let imp: Imp = std::mem::transmute(
                    always_yes as extern "C-unwind" fn(*mut NSWindow, Sel) -> Bool,
                );
                objc2::ffi::class_replaceMethod(
                    panel_class as *const AnyClass as *mut AnyClass,
                    key_sel,
                    imp,
                    objc2::ffi::method_getTypeEncoding(m),
                );
            }
        }

        // ── Move the WKWebView from the Tauri window into the panel ──
        // We use addSubview: which automatically removes the view from
        // its old superview.  Crucially we do NOT replace the Tauri
        // window's contentView — tao keeps an internal reference to it
        // and replacing it causes a crash on mouse events.
        let content_view: *mut AnyObject = objc2::msg_send![ns_window, contentView];
        if !content_view.is_null() {
            let subviews: *mut AnyObject = objc2::msg_send![content_view, subviews];
            let count: usize = objc2::msg_send![subviews, count];
            if count > 0 {
                let wk: *mut AnyObject = objc2::msg_send![subviews, objectAtIndex: 0usize];

                // addSubview: on the panel's contentView automatically
                // removes `wk` from the Tauri window's contentView.
                let pcv: *mut AnyObject = objc2::msg_send![raw, contentView];
                let _: () = objc2::msg_send![pcv, addSubview: wk];
                let bounds: NSRect = objc2::msg_send![pcv, bounds];
                let _: () = objc2::msg_send![wk, setFrame: bounds];
                // NSViewWidthSizable(2) | NSViewHeightSizable(16) = 18
                let _: () = objc2::msg_send![wk, setAutoresizingMask: 18usize];

                eprintln!("[Atoll] WKWebView moved to floating panel");
                ime_overlay::patch_view_tree(wk);
                ime_overlay::patch_view_tree(pcv);
            }
        }

        panel_store::set_tauri(ns_window as *const NSWindow as *mut std::ffi::c_void);

        // The Tauri window is now content-less; keep it permanently
        // ignoring mouse events so it never blocks the panel.
        let _: () = objc2::msg_send![ns_window, setIgnoresMouseEvents: Bool::YES];

        // Panel starts with ignoresMouseEvents=YES (compact mode).
        // The mode system will toggle this via set_island_cursor_events_ignored.
        let _: () = objc2::msg_send![raw, setIgnoresMouseEvents: Bool::YES];
        let _: () = objc2::msg_send![raw, orderFrontRegardless];

        panel_store::set(raw as *mut std::ffi::c_void);
        ime_overlay::install_observer();

        let is_floating: Bool = objc2::msg_send![raw, isFloatingPanel];
        eprintln!(
            "[Atoll] floating panel ready, floating={}, level={}",
            is_floating.as_bool(),
            {
                let lvl: isize = objc2::msg_send![raw, level];
                lvl
            },
        );
    });
}

fn apply_accepts_first_mouse(ns_window: &objc2_app_kit::NSWindow) {
    use std::sync::OnceLock;

    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};

    extern "C-unwind" fn always_accepts(
        _view: *mut AnyObject,
        _sel: Sel,
        _event: *mut AnyObject,
    ) -> bool {
        true
    }

    unsafe fn patch_view_class(view: *mut AnyObject) {
        if view.is_null() {
            return;
        }
        let class = (&*view).class();
        let selector = objc2::sel!(acceptsFirstMouse:);
        let Some(method) = class.instance_method(selector) else {
            return;
        };
        let implementation: Imp = std::mem::transmute(
            always_accepts as extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> bool,
        );
        objc2::ffi::class_replaceMethod(
            class as *const AnyClass as *mut AnyClass,
            selector,
            implementation,
            objc2::ffi::method_getTypeEncoding(method),
        );
    }

    static VIEW_PATCHED: OnceLock<()> = OnceLock::new();
    VIEW_PATCHED.get_or_init(|| unsafe {
        // Patch the Tauri window's contentView.
        let cv: *mut AnyObject = objc2::msg_send![ns_window, contentView];
        patch_view_class(cv);

        // Also patch the floating panel's views (contentView + WKWebView).
        let panel_ptr = panel_store::get_raw();
        if !panel_ptr.is_null() {
            let pcv: *mut AnyObject = objc2::msg_send![panel_ptr as *mut AnyObject, contentView];
            patch_view_class(pcv);
            if !pcv.is_null() {
                let subviews: *mut AnyObject = objc2::msg_send![pcv, subviews];
                let count: usize = objc2::msg_send![subviews, count];
                for i in 0..count {
                    let sv: *mut AnyObject = objc2::msg_send![subviews, objectAtIndex: i];
                    patch_view_class(sv);
                    ime_overlay::patch_view_tree(sv);
                }
            }
            ime_overlay::patch_view_tree(pcv);
        }
    });
}

fn apply_macos_unconstrained_window_class(ns_window: &objc2_app_kit::NSWindow) {
    use std::sync::OnceLock;

    use objc2::runtime::{AnyClass, Imp, Sel};
    use objc2::sel;
    use objc2_app_kit::{NSScreen, NSWindow};
    use objc2_foundation::NSRect;

    extern "C-unwind" fn unconstrained_frame(
        _window: *mut NSWindow,
        _selector: Sel,
        frame: NSRect,
        _screen: *mut NSScreen,
    ) -> NSRect {
        frame
    }

    static WINDOW_CLASS_PATCHED: OnceLock<()> = OnceLock::new();
    WINDOW_CLASS_PATCHED.get_or_init(|| {
        let selector = sel!(constrainFrameRect:toScreen:);
        let class = ns_window.class();
        let method = class
            .instance_method(selector)
            .expect("NSWindow constrainFrameRect:toScreen: should exist");
        unsafe {
            let implementation: Imp = std::mem::transmute(
                unconstrained_frame
                    as extern "C-unwind" fn(*mut NSWindow, Sel, NSRect, *mut NSScreen) -> NSRect,
            );
            objc2::ffi::class_replaceMethod(
                class as *const AnyClass as *mut AnyClass,
                selector,
                implementation,
                objc2::ffi::method_getTypeEncoding(method),
            );
        }
    });
}

unsafe fn with_disabled_ca_actions(f: impl FnOnce()) {
    use objc2::runtime::{AnyClass, Bool};

    if let Some(cls) = AnyClass::get(c"CATransaction") {
        let _: () = objc2::msg_send![cls, begin];
        let _: () = objc2::msg_send![cls, setDisableActions: Bool::YES];
        f();
        let _: () = objc2::msg_send![cls, commit];
    } else {
        f();
    }
}

unsafe fn apply_content_view_corner_mask(ns_window: &objc2_app_kit::NSWindow, radius: f64) {
    use objc2::runtime::{AnyObject, Bool};
    use objc2::sel;
    use objc2_foundation::NSString;

    let cv: *mut AnyObject = objc2::msg_send![ns_window, contentView];
    if cv.is_null() {
        return;
    }
    let mut layer: *mut AnyObject = objc2::msg_send![cv, layer];
    if layer.is_null() {
        let _: () = objc2::msg_send![cv, setWantsLayer: Bool::YES];
        layer = objc2::msg_send![cv, layer];
        if layer.is_null() {
            return;
        }
    }

    let masked_corners: usize = objc2::msg_send![layer, maskedCorners];
    if masked_corners != 3_usize {
        let _: () = objc2::msg_send![layer, setMasksToBounds: Bool::YES];
        // kCALayerMinXMinYCorner(1) | kCALayerMaxXMinYCorner(2) = bottom corners in CG coords
        let _: () = objc2::msg_send![layer, setMaskedCorners: 3_usize];
        let responds: Bool = objc2::msg_send![layer, respondsToSelector: sel!(setCornerCurve:)];
        if responds.as_bool() {
            let continuous = NSString::from_str("continuous");
            let _: () = objc2::msg_send![layer, setCornerCurve: &*continuous];
        }
    }

    let current_radius: f64 = objc2::msg_send![layer, cornerRadius];
    if (current_radius - radius).abs() >= 0.05 {
        with_disabled_ca_actions(|| {
            let _: () = objc2::msg_send![layer, setCornerRadius: radius];
        });
    }
}

/// Shortest distance (in AppKit logical points) from the global cursor to the
/// island window frame; 0.0 when inside the rect.
pub fn cursor_distance_to_island_points(window: &WebviewWindow) -> Option<f64> {
    let (min_x, min_y, max_x, max_y) = island_window_frame_points(window)?;
    let (cursor_x, cursor_y) = global_cursor_point_appkit();
    if !cursor_x.is_finite() || !cursor_y.is_finite() {
        return None;
    }
    let dx = if cursor_x < min_x {
        min_x - cursor_x
    } else if cursor_x > max_x {
        cursor_x - max_x
    } else {
        0.0
    };
    let dy = if cursor_y < min_y {
        min_y - cursor_y
    } else if cursor_y > max_y {
        cursor_y - max_y
    } else {
        0.0
    };
    Some(dx.hypot(dy))
}

pub fn screen_geometry_for_monitor(
    window: &WebviewWindow,
    monitor_name: Option<&str>,
    monitor_x: f64,
    monitor_width: f64,
) -> Option<ScreenGeometry> {
    with_nsscreen_for_monitor(window, monitor_name, monitor_x, monitor_width, |screen| {
        let frame = screen.frame();
        ScreenGeometry {
            origin_y: frame.origin.y,
            height: frame.size.height,
        }
    })
}

/// Cursor position in AppKit global points (primary-display bottom-left
/// origin), read straight from NSEvent so it stays comparable with
/// `NSWindow::frame` on every display. tao's `cursor_position` instead
/// rescales the point coordinates by the primary display's scale factor
/// while `outer_position` uses the window's own scale factor, so the two
/// cannot be compared on mixed-DPI multi-display setups.
pub fn global_cursor_point_appkit() -> (f64, f64) {
    let Some(class) = objc2::runtime::AnyClass::get(c"NSEvent") else {
        return (f64::NAN, f64::NAN);
    };
    let point: objc2_foundation::NSPoint = unsafe { objc2::msg_send![class, mouseLocation] };
    (point.x, point.y)
}

/// The island window's frame as `(min_x, min_y, max_x, max_y)` in AppKit
/// global points — the same coordinate space as
/// [`global_cursor_point_appkit`], on every display.
pub fn island_window_frame_points(window: &WebviewWindow) -> Option<(f64, f64, f64, f64)> {
    let ns_window_ptr = window.ns_window().ok()?;
    if ns_window_ptr.is_null() {
        return None;
    }
    unsafe {
        let ns_window = &*(ns_window_ptr.cast::<objc2_app_kit::NSWindow>());
        let frame = ns_window.frame();
        Some((
            frame.origin.x,
            frame.origin.y,
            frame.origin.x + frame.size.width,
            frame.origin.y + frame.size.height,
        ))
    }
}

pub fn remember_frontmost_app(app: &AppHandle) {
    let own_pid = std::process::id() as i32;
    unsafe {
        let Some(ws_class) = objc2::runtime::AnyClass::get(c"NSWorkspace") else {
            return;
        };
        let workspace: *mut objc2::runtime::AnyObject = objc2::msg_send![ws_class, sharedWorkspace];
        if workspace.is_null() {
            return;
        }
        let front: *mut objc2::runtime::AnyObject =
            objc2::msg_send![workspace, frontmostApplication];
        if front.is_null() {
            return;
        }
        let pid: i32 = objc2::msg_send![front, processIdentifier];
        if pid <= 0 || pid == own_pid {
            return;
        }
        if let Ok(mut guard) = app.state::<AppState>().previous_app_pid.lock() {
            *guard = Some(pid as i64);
        }
    }
}

unsafe fn activate_app_by_pid(pid: i32) -> bool {
    let Some(cls) = objc2::runtime::AnyClass::get(c"NSRunningApplication") else {
        return false;
    };
    let running: *mut objc2::runtime::AnyObject =
        objc2::msg_send![cls, runningApplicationWithProcessIdentifier: pid];
    if running.is_null() {
        return false;
    }
    let options: usize = 1 << 1;
    let ok: objc2::runtime::Bool = objc2::msg_send![running, activateWithOptions: options];
    ok.as_bool()
}

/// Execute `f` synchronously on the macOS main thread, avoiding a deadlock
/// if the caller is already running on the main thread.
fn run_on_main_thread_sync_with<T, F, D>(
    on_main_thread: bool,
    label: &str,
    f: F,
    dispatch: D,
) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    D: FnOnce(Box<dyn FnOnce() + Send + 'static>) -> Result<(), String>,
{
    if on_main_thread {
        return Ok(f());
    }

    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    dispatch(Box::new(move || {
        let _ = tx.send(f());
    }))?;

    match rx.recv_timeout(std::time::Duration::from_secs(2)) {
        Ok(result) => Ok(result),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            Err(format!("{label} dispatch timed out"))
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            Err(format!("{label} dispatch channel closed"))
        }
    }
}

fn run_on_main_thread_sync<T, F>(app: &AppHandle, label: &str, f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    run_on_main_thread_sync_with(is_main_thread(), label, f, |task| {
        app.run_on_main_thread(task)
            .map_err(|error| format!("Failed to dispatch {label}: {error}"))
    })
}

pub fn try_restore_previous_app_focus(app: &AppHandle, state: &AppState) -> bool {
    let previous = state
        .previous_app_pid
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());

    let Some(pid) = previous else {
        return false;
    };

    run_on_main_thread_sync(app, "previous app focus restore", move || unsafe {
        activate_app_by_pid(pid as i32)
    })
    .unwrap_or(false)
}

pub fn deactivate_atoll_app(app: &AppHandle) {
    let _ = run_on_main_thread_sync(app, "Atoll deactivation", deactivate_own_application);
}

pub fn activate_codex_app(app: &AppHandle) -> Result<(), String> {
    focus_macos_app(app, "Codex", CODEX_DESKTOP_BUNDLE_IDS, false)
}

pub fn focus_codex_app(app: &AppHandle) -> Result<(), String> {
    focus_macos_app(app, "Codex", CODEX_DESKTOP_BUNDLE_IDS, true)
}

pub fn activate_claude_app(app: &AppHandle) -> Result<(), String> {
    focus_macos_app(app, "Claude", CLAUDE_DESKTOP_BUNDLE_IDS, false)
}

pub fn focus_claude_app(app: &AppHandle) -> Result<(), String> {
    focus_macos_app(app, "Claude", CLAUDE_DESKTOP_BUNDLE_IDS, true)
}

pub fn activate_zcode_app(app: &AppHandle) -> Result<(), String> {
    focus_macos_app(app, "ZCode", ZCODE_DESKTOP_BUNDLE_IDS, false)
}

pub fn focus_zcode_app(app: &AppHandle) -> Result<(), String> {
    focus_macos_app(app, "ZCode", ZCODE_DESKTOP_BUNDLE_IDS, true)
}

pub fn focus_cursor_app(app: &AppHandle) -> Result<(), String> {
    focus_macos_app(app, "Cursor", CURSOR_BUNDLE_IDS, true)
}

pub fn focus_antigravity_app(app: &AppHandle) -> Result<(), String> {
    focus_macos_app(app, "Antigravity", ANTIGRAVITY_BUNDLE_IDS, true)
}

const ANTIGRAVITY_BUNDLE_IDS: &[&str] = &["com.google.antigravity"];

#[allow(dead_code)]
pub(crate) fn is_antigravity_app_running() -> bool {
    is_any_bundle_running(ANTIGRAVITY_BUNDLE_IDS)
}

fn is_any_bundle_running(bundle_ids: &[&str]) -> bool {
    unsafe {
        let Some(cls) = objc2::runtime::AnyClass::get(c"NSRunningApplication") else {
            return false;
        };
        for bundle_id in bundle_ids {
            let bundle = objc2_foundation::NSString::from_str(bundle_id);
            let apps: *mut objc2::runtime::AnyObject = objc2::msg_send![
                cls,
                runningApplicationsWithBundleIdentifier: &*bundle
            ];
            if apps.is_null() {
                continue;
            }
            let count: usize = objc2::msg_send![apps, count];
            if count > 0 {
                return true;
            }
        }
        false
    }
}

fn activate_running_app_by_bundle_or_name(bundle_ids: &[&str], app_name: &str) -> bool {
    const ACTIVATE_ALL_WINDOWS: usize = 1;
    const ACTIVATE_IGNORING_OTHER_APPS: usize = 1 << 1;
    let options = ACTIVATE_ALL_WINDOWS | ACTIVATE_IGNORING_OTHER_APPS;
    let target_name = app_name.to_lowercase();

    unsafe {
        let Some(ws_class) = objc2::runtime::AnyClass::get(c"NSWorkspace") else {
            return false;
        };
        let workspace: *mut objc2::runtime::AnyObject = objc2::msg_send![ws_class, sharedWorkspace];
        if workspace.is_null() {
            return false;
        }
        let apps: *mut objc2::runtime::AnyObject = objc2::msg_send![workspace, runningApplications];
        if apps.is_null() {
            return false;
        }
        let count: usize = objc2::msg_send![apps, count];
        for pass in 0..2 {
            for index in 0..count {
                let running: *mut objc2::runtime::AnyObject =
                    objc2::msg_send![apps, objectAtIndex: index];
                if running.is_null() {
                    continue;
                }
                let matched = if pass == 0 {
                    let bundle: *mut objc2_foundation::NSString =
                        objc2::msg_send![running, bundleIdentifier];
                    !bundle.is_null() && bundle_ids.contains(&(*bundle).to_string().as_str())
                } else {
                    let name: *mut objc2_foundation::NSString =
                        objc2::msg_send![running, localizedName];
                    !name.is_null() && (*name).to_string().to_lowercase() == target_name
                };
                if !matched {
                    continue;
                }
                let _: objc2::runtime::Bool = objc2::msg_send![running, unhide];
                let ok: objc2::runtime::Bool =
                    objc2::msg_send![running, activateWithOptions: options];
                if ok.as_bool() {
                    return true;
                }
            }
        }
        false
    }
}

fn run_open_app_by_name(app_name: &str) -> bool {
    Command::new("/usr/bin/open")
        .args(["-a", app_name])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn activate_app_via_applescript(app_name: &str) -> bool {
    let escaped = app_name.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(r#"tell application "{escaped}" to activate"#);
    Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn focus_macos_app(
    app: &AppHandle,
    app_name: &str,
    bundle_ids: &[&str],
    launch_if_needed: bool,
) -> Result<(), String> {
    let app_name_owned = app_name.to_string();
    let bundles_owned: Vec<String> = bundle_ids.iter().map(|s| (*s).to_string()).collect();
    let activated_native = run_on_main_thread_sync(app, "app focus deactivate", move || {
        deactivate_own_application();
        let refs: Vec<&str> = bundles_owned.iter().map(String::as_str).collect();
        activate_running_app_by_bundle_or_name(&refs, &app_name_owned)
    })?;

    // Run `/usr/bin/open` / `osascript` off the main thread so window
    // animations never stall. `open -a` also unminimizes and switches Spaces.
    let focused = if launch_if_needed || !activated_native {
        run_open_app_by_name(app_name) || activated_native || activate_app_via_applescript(app_name)
    } else {
        activated_native
    };
    if !focused {
        return Err(format!("Failed to focus {app_name}"));
    }

    let _ = run_on_main_thread_sync(app, "ensure island visible", ensure_island_panel_visible);
    Ok(())
}

fn detect_running_terminal_app() -> Option<String> {
    const PREFERRED: &[&str] = &[
        "Ghostty",
        "iTerm2",
        "iTerm",
        "Warp",
        "WezTerm",
        "kitty",
        "Alacritty",
        "Hyper",
        "Tabby",
        "Rio",
    ];
    unsafe {
        let ws_class = objc2::runtime::AnyClass::get(c"NSWorkspace")?;
        let workspace: *mut objc2::runtime::AnyObject = objc2::msg_send![ws_class, sharedWorkspace];
        if workspace.is_null() {
            return None;
        }
        let apps: *mut objc2::runtime::AnyObject = objc2::msg_send![workspace, runningApplications];
        if apps.is_null() {
            return None;
        }
        let count: usize = objc2::msg_send![apps, count];
        let mut names = Vec::with_capacity(count);
        for index in 0..count {
            let running: *mut objc2::runtime::AnyObject =
                objc2::msg_send![apps, objectAtIndex: index];
            if running.is_null() {
                continue;
            }
            let name: *mut objc2_foundation::NSString = objc2::msg_send![running, localizedName];
            if !name.is_null() {
                names.push((*name).to_string());
            }
        }
        for preferred in PREFERRED {
            if names.iter().any(|n| n.eq_ignore_ascii_case(preferred)) {
                return Some(if *preferred == "iTerm" {
                    "iTerm2".to_string()
                } else {
                    (*preferred).to_string()
                });
            }
        }
        if names.iter().any(|n| n.eq_ignore_ascii_case("Terminal")) {
            return Some("Terminal".to_string());
        }
        None
    }
}

pub fn detect_cursor_session_host_from_peer_pid(pid: u32) -> SessionHost {
    if is_in_cursor_tree(pid) {
        return SessionHost::CursorIde;
    }
    SessionHost::Unknown
}

pub(crate) fn is_cursor_app_running() -> bool {
    is_any_bundle_running(CURSOR_BUNDLE_IDS)
}

fn is_in_cursor_tree(mut pid: u32) -> bool {
    for _ in 0..32 {
        if pid <= 1 {
            return false;
        }
        if is_cursor_process(pid) {
            return true;
        }
        let output = match super::command_output_with_timeout(
            Command::new("/bin/ps").args(["-p", &pid.to_string(), "-o", "ppid="]),
            std::time::Duration::from_secs(2),
        ) {
            Ok(output) => output,
            Err(_) => return false,
        };
        let ppid_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        pid = match ppid_str.parse::<u32>() {
            Ok(ppid) => ppid,
            Err(_) => return false,
        };
    }
    false
}

fn is_cursor_process(pid: u32) -> bool {
    bundle_id_for_pid(pid as i32).is_some_and(|bundle| CURSOR_BUNDLE_IDS.contains(&bundle.as_str()))
}

fn deactivate_own_application() {
    unsafe {
        let Some(ns_app_class) = objc2::runtime::AnyClass::get(c"NSApplication") else {
            return;
        };
        let ns_app: *mut objc2::runtime::AnyObject =
            objc2::msg_send![ns_app_class, sharedApplication];
        if !ns_app.is_null() {
            let _: () = objc2::msg_send![ns_app, deactivate];
        }
    }
}

pub fn finish_show_for_approval(window: &WebviewWindow, app: &AppHandle, request_focus: bool) {
    let window_for_main_thread = window.clone();
    let app_for_focus = app.clone();
    let _ = window.run_on_main_thread(move || {
        let _ = window_for_main_thread.show();
        if request_focus {
            remember_frontmost_app(&app_for_focus);
            let _ = window_for_main_thread.set_focus();
        }
        let panel_ptr = panel_store::get_raw();
        if !panel_ptr.is_null() {
            unsafe {
                let panel_ptr = panel_ptr as *mut objc2::runtime::AnyObject;
                if ime_overlay::should_order_island_front() {
                    let _: () = objc2::msg_send![panel_ptr, orderFrontRegardless];
                }
                if request_focus {
                    if let Some(ns_app_class) = objc2::runtime::AnyClass::get(c"NSApplication") {
                        let ns_app: *mut objc2::runtime::AnyObject =
                            objc2::msg_send![ns_app_class, sharedApplication];
                        if !ns_app.is_null() {
                            let _: () = objc2::msg_send![
                                ns_app,
                                activateIgnoringOtherApps: objc2::runtime::Bool::YES
                            ];
                        }
                    }
                    let _: () = objc2::msg_send![
                        panel_ptr,
                        makeKeyAndOrderFront: std::ptr::null_mut::<objc2::runtime::AnyObject>()
                    ];
                }
            }
        }
    });
}

const KNOWN_TERMINALS: &[(&str, &str)] = &[
    ("ghostty", "Ghostty"),
    ("Ghostty", "Ghostty"),
    ("iTerm2", "iTerm2"),
    ("iTerm2-Server", "iTerm2"),
    ("Terminal", "Terminal"),
    ("kitty", "kitty"),
    ("alacritty", "Alacritty"),
    ("Alacritty", "Alacritty"),
    ("wezterm-gui", "WezTerm"),
    ("WezTerm", "WezTerm"),
    ("Hyper", "Hyper"),
    ("tabby", "Tabby"),
    ("rio", "Rio"),
    ("stable", "Warp"),
    ("Warp", "Warp"),
    ("zed", "Zed"),
    ("Zed", "Zed"),
];

const KNOWN_HOST_APPS: &[&str] = &[
    "Ghostty",
    "iTerm",
    "iTerm2",
    "Terminal",
    "Warp",
    "WezTerm",
    "kitty",
    "Alacritty",
    "Hyper",
    "Tabby",
    "Rio",
    "Visual Studio Code",
    "Visual Studio Code - Insiders",
    "Cursor",
    "Antigravity",
    "Windsurf",
    "Zed",
    "WebStorm",
    "IntelliJ IDEA",
    "PyCharm",
    "GoLand",
    "RustRover",
    "Fleet",
    "Trae",
    "Sublime Text",
    "Nova",
];

fn terminal_or_ide_app_from_comm(comm: &str) -> Option<String> {
    if let Some(pos) = comm.find(".app/Contents/") {
        let prefix = &comm[..pos];
        let app_name = prefix.rsplit('/').next().unwrap_or(prefix).trim();
        if app_name.is_empty() || app_name.eq_ignore_ascii_case("Atoll") {
            return None;
        }
        for known in KNOWN_HOST_APPS {
            if app_name.eq_ignore_ascii_case(known) {
                return Some(if *known == "iTerm" {
                    "iTerm2".to_string()
                } else {
                    (*known).to_string()
                });
            }
        }
    }
    let basename = comm.rsplit('/').next().unwrap_or(comm).trim();
    for &(pattern, app_name) in KNOWN_TERMINALS {
        if basename == pattern {
            return Some(app_name.to_string());
        }
    }
    None
}

fn parse_lsof_cwd_line(line: &str) -> Option<(u32, &str)> {
    let mut parts = line.split_whitespace();
    let _cmd = parts.next()?;
    let pid = parts.next()?.parse::<u32>().ok()?;
    let path_idx = line.find(" /")?;
    let path = line[path_idx + 1..].trim_end();
    if path.is_empty() {
        return None;
    }
    Some((pid, path))
}

use super::SessionHost;

fn claude_cwd_signals(cwd: &str) -> (bool, bool) {
    let mut has_terminal_claude = false;
    let mut has_desktop_claude = false;
    for pid in pids_with_cwd(cwd) {
        if find_terminal_ancestor(pid).is_some() && is_claude_related_process(pid) {
            has_terminal_claude = true;
        } else if find_terminal_ancestor(pid).is_none() && is_in_claude_desktop_tree(pid) {
            has_desktop_claude = true;
        }
    }
    (has_terminal_claude, has_desktop_claude)
}

fn frontmost_app_pid() -> Option<u32> {
    unsafe {
        let ws_class = objc2::runtime::AnyClass::get(c"NSWorkspace")?;
        let workspace: *mut objc2::runtime::AnyObject = objc2::msg_send![ws_class, sharedWorkspace];
        if workspace.is_null() {
            return None;
        }
        let front: *mut objc2::runtime::AnyObject =
            objc2::msg_send![workspace, frontmostApplication];
        if front.is_null() {
            return None;
        }
        let pid: i32 = objc2::msg_send![front, processIdentifier];
        if pid <= 0 {
            None
        } else {
            Some(pid as u32)
        }
    }
}

fn is_claude_desktop_app_pid(pid: u32) -> bool {
    if find_terminal_ancestor(pid).is_some() {
        return false;
    }
    is_claude_desktop_pid(pid) || is_in_claude_desktop_tree(pid)
}

pub fn resolve_claude_session_host(cwd: &str, hint_pid: Option<u32>) -> SessionHost {
    if cwd.is_empty() || cwd == "." {
        return SessionHost::Unknown;
    }

    if let Some(pid) = hint_pid {
        if is_claude_desktop_app_pid(pid) {
            return SessionHost::ClaudeDesktop;
        }
        if is_terminal_pid(pid) {
            return SessionHost::ClaudeCli;
        }
    }

    let (has_terminal_claude, has_desktop_claude) = claude_cwd_signals(cwd);
    match (has_terminal_claude, has_desktop_claude) {
        (true, false) => return SessionHost::ClaudeCli,
        (false, true) => return SessionHost::ClaudeDesktop,
        (true, true) => return SessionHost::Unknown,
        (false, false) => {}
    }

    if frontmost_is_claude_desktop() {
        return SessionHost::ClaudeDesktop;
    }

    if frontmost_is_terminal() {
        return SessionHost::ClaudeCli;
    }

    SessionHost::Unknown
}

pub fn detect_claude_session_host(cwd: &str) -> SessionHost {
    resolve_claude_session_host(cwd, None)
}

pub fn detect_codex_session_host_from_peer_pid(pid: u32) -> SessionHost {
    if find_terminal_ancestor(pid).is_some() {
        return SessionHost::CodexCli;
    }
    if is_in_codex_desktop_tree(pid) {
        return SessionHost::CodexDesktop;
    }
    SessionHost::Unknown
}

/// Walk the peer process's ancestry to determine if it originates from a
/// terminal (CLI) or Claude Desktop.  This is the most reliable method when
/// both Desktop and CLI share a working directory, because the frontmost app
/// hint becomes ambiguous (e.g. when Cursor is in the foreground).
pub fn detect_session_host_from_peer_pid(pid: u32) -> SessionHost {
    if find_terminal_ancestor(pid).is_some() {
        return SessionHost::ClaudeCli;
    }
    if is_in_claude_desktop_tree(pid) {
        return SessionHost::ClaudeDesktop;
    }
    SessionHost::Unknown
}

/// Snapshot frontmost app at hook time, before Atoll steals focus.
/// If Atoll is already frontmost (rapid-fire approvals), fall back to previous_app_pid.
pub fn detect_claude_session_host_at_hook(cwd: &str, previous_app_pid: Option<i64>) -> SessionHost {
    let own_pid = std::process::id();
    let frontmost = frontmost_app_pid();

    let hint = match frontmost {
        Some(pid) if pid != own_pid => Some(pid),
        _ => previous_app_pid.map(|p| p as u32),
    };

    resolve_claude_session_host(cwd, hint)
}

fn codex_cwd_signals(cwd: &str) -> (bool, bool) {
    let mut has_terminal_codex = false;
    let mut has_desktop_codex = false;
    for pid in pids_with_cwd(cwd) {
        if find_terminal_ancestor(pid).is_some() && is_codex_related_process(pid) {
            has_terminal_codex = true;
        } else if find_terminal_ancestor(pid).is_none() && is_in_codex_desktop_tree(pid) {
            has_desktop_codex = true;
        }
    }
    (has_terminal_codex, has_desktop_codex)
}

pub fn resolve_codex_session_host(cwd: &str, hint_pid: Option<u32>) -> SessionHost {
    if cwd.is_empty() || cwd == "." {
        return SessionHost::Unknown;
    }

    if let Some(pid) = hint_pid {
        if is_codex_desktop_app_pid(pid) {
            return SessionHost::CodexDesktop;
        }
        if is_terminal_pid(pid) {
            return SessionHost::CodexCli;
        }
    }

    let (has_terminal_codex, has_desktop_codex) = codex_cwd_signals(cwd);
    match (has_terminal_codex, has_desktop_codex) {
        (true, false) => return SessionHost::CodexCli,
        (false, true) => return SessionHost::CodexDesktop,
        (true, true) => return SessionHost::Unknown,
        (false, false) => {}
    }

    if frontmost_is_codex_desktop() {
        return SessionHost::CodexDesktop;
    }

    if frontmost_is_terminal() {
        return SessionHost::CodexCli;
    }

    SessionHost::Unknown
}

pub fn detect_codex_session_host(cwd: &str) -> SessionHost {
    resolve_codex_session_host(cwd, None)
}

pub fn detect_codex_session_host_at_hook(cwd: &str, previous_app_pid: Option<i64>) -> SessionHost {
    let own_pid = std::process::id();
    let frontmost = frontmost_app_pid();

    let hint = match frontmost {
        Some(pid) if pid != own_pid => Some(pid),
        _ => previous_app_pid.map(|p| p as u32),
    };

    resolve_codex_session_host(cwd, hint)
}

pub(crate) fn frontmost_is_codex_desktop() -> bool {
    frontmost_app_pid().is_some_and(is_codex_desktop_app_pid)
}

pub(crate) fn is_codex_desktop_app_running() -> bool {
    unsafe {
        let Some(cls) = objc2::runtime::AnyClass::get(c"NSRunningApplication") else {
            return false;
        };
        for bundle_id in CODEX_DESKTOP_BUNDLE_IDS {
            let bundle = objc2_foundation::NSString::from_str(bundle_id);
            let apps: *mut objc2::runtime::AnyObject = objc2::msg_send![
                cls,
                runningApplicationsWithBundleIdentifier: &*bundle
            ];
            if apps.is_null() {
                continue;
            }
            let count: usize = objc2::msg_send![apps, count];
            if count > 0 {
                return true;
            }
        }
        false
    }
}

fn is_in_codex_desktop_tree(mut pid: u32) -> bool {
    for _ in 0..32 {
        if pid <= 1 {
            return false;
        }
        if is_codex_desktop_process(pid) {
            return true;
        }
        let output = match super::command_output_with_timeout(
            Command::new("ps").args(["-p", &pid.to_string(), "-o", "ppid="]),
            std::time::Duration::from_secs(2),
        ) {
            Ok(output) => output,
            Err(_) => return false,
        };
        let ppid_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        pid = match ppid_str.parse::<u32>() {
            Ok(ppid) => ppid,
            Err(_) => return false,
        };
    }
    false
}

const CODEX_DESKTOP_BUNDLE_IDS: &[&str] = &["com.openai.codex"];

const CURSOR_BUNDLE_IDS: &[&str] = &["com.todesktop.230313mzl4w4u92"];

fn is_codex_desktop_bundle(bundle: &str) -> bool {
    CODEX_DESKTOP_BUNDLE_IDS.contains(&bundle)
}

fn command_line_matches_codex(command_line: &str) -> bool {
    let trimmed = command_line.trim();
    trimmed == "codex"
        || trimmed.ends_with("/codex")
        || trimmed.contains("/codex ")
        || trimmed.ends_with("/codex-cli")
        || command_line.contains("Codex.app")
        || command_line.contains("Codex Helper")
        || command_line.contains("com.openai.codex")
}

fn is_codex_related_process(pid: u32) -> bool {
    if is_codex_desktop_pid(pid) {
        return true;
    }
    if process_executable(pid).is_some_and(|comm| command_line_matches_codex(&comm)) {
        return true;
    }
    process_command_line(pid).is_some_and(|args| command_line_matches_codex(&args))
}

fn is_codex_desktop_process(pid: u32) -> bool {
    if find_terminal_ancestor(pid).is_some() {
        return false;
    }
    if is_codex_desktop_pid(pid) {
        return true;
    }
    if process_executable(pid).is_some_and(|comm| command_line_matches_codex(&comm)) {
        return true;
    }
    process_command_line(pid).is_some_and(|args| command_line_matches_codex(&args))
}

fn is_codex_desktop_app_pid(pid: u32) -> bool {
    if find_terminal_ancestor(pid).is_some() {
        return false;
    }
    is_codex_desktop_pid(pid) || is_in_codex_desktop_tree(pid)
}

fn is_codex_desktop_pid(pid: u32) -> bool {
    bundle_id_for_pid(pid as i32)
        .as_deref()
        .is_some_and(is_codex_desktop_bundle)
}

const ZCODE_DESKTOP_BUNDLE_IDS: &[&str] = &["dev.zcode.app"];

fn is_zcode_desktop_bundle(bundle: &str) -> bool {
    ZCODE_DESKTOP_BUNDLE_IDS.contains(&bundle)
}

fn is_zcode_desktop_pid(pid: u32) -> bool {
    bundle_id_for_pid(pid as i32)
        .as_deref()
        .is_some_and(is_zcode_desktop_bundle)
}

pub(crate) fn is_zcode_desktop_app_running() -> bool {
    unsafe {
        let Some(cls) = objc2::runtime::AnyClass::get(c"NSRunningApplication") else {
            return false;
        };
        for bundle_id in ZCODE_DESKTOP_BUNDLE_IDS {
            let bundle = objc2_foundation::NSString::from_str(bundle_id);
            let apps: *mut objc2::runtime::AnyObject = objc2::msg_send![
                cls,
                runningApplicationsWithBundleIdentifier: &*bundle
            ];
            if apps.is_null() {
                continue;
            }
            let count: usize = objc2::msg_send![apps, count];
            if count > 0 {
                return true;
            }
        }
        false
    }
}

fn is_in_zcode_desktop_tree(mut pid: u32) -> bool {
    for _ in 0..32 {
        if pid <= 1 {
            return false;
        }
        if is_zcode_desktop_process(pid) {
            return true;
        }
        let output = match super::command_output_with_timeout(
            Command::new("ps").args(["-p", &pid.to_string(), "-o", "ppid="]),
            std::time::Duration::from_secs(2),
        ) {
            Ok(output) => output,
            Err(_) => return false,
        };
        let ppid_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        pid = match ppid_str.parse::<u32>() {
            Ok(ppid) => ppid,
            Err(_) => return false,
        };
    }
    false
}

fn command_line_matches_zcode(command_line: &str) -> bool {
    let trimmed = command_line.trim();
    trimmed == "zcode"
        || trimmed.ends_with("/zcode")
        || trimmed.contains("/zcode ")
        || command_line.contains("ZCode.app")
        || command_line.contains("ZCode Helper")
        || command_line.contains("dev.zcode.app")
}

fn is_zcode_related_process(pid: u32) -> bool {
    if is_zcode_desktop_pid(pid) {
        return true;
    }
    if process_executable(pid).is_some_and(|comm| command_line_matches_zcode(&comm)) {
        return true;
    }
    process_command_line(pid).is_some_and(|args| command_line_matches_zcode(&args))
}

fn is_zcode_desktop_process(pid: u32) -> bool {
    if find_terminal_ancestor(pid).is_some() {
        return false;
    }
    if is_zcode_desktop_pid(pid) {
        return true;
    }
    if process_executable(pid).is_some_and(|comm| command_line_matches_zcode(&comm)) {
        return true;
    }
    process_command_line(pid).is_some_and(|args| command_line_matches_zcode(&args))
}

pub(crate) fn frontmost_is_zcode_desktop() -> bool {
    frontmost_app_pid().is_some_and(|pid| {
        !is_terminal_pid(pid) && (is_zcode_desktop_pid(pid) || is_in_zcode_desktop_tree(pid))
    })
}

fn zcode_cwd_signals(cwd: &str) -> (bool, bool) {
    let mut has_terminal_zcode = false;
    let mut has_desktop_zcode = false;
    for pid in pids_with_cwd(cwd) {
        if find_terminal_ancestor(pid).is_some() && is_zcode_related_process(pid) {
            has_terminal_zcode = true;
        } else if find_terminal_ancestor(pid).is_none() && is_in_zcode_desktop_tree(pid) {
            has_desktop_zcode = true;
        }
    }
    (has_terminal_zcode, has_desktop_zcode)
}

pub fn resolve_zcode_session_host(cwd: &str, hint_pid: Option<u32>) -> SessionHost {
    if cwd.is_empty() || cwd == "." {
        return SessionHost::Unknown;
    }

    if let Some(pid) = hint_pid {
        if is_zcode_desktop_pid(pid) || is_in_zcode_desktop_tree(pid) {
            return SessionHost::ZcodeDesktop;
        }
        if is_terminal_pid(pid) {
            return SessionHost::ZcodeCli;
        }
    }

    let (has_terminal_zcode, has_desktop_zcode) = zcode_cwd_signals(cwd);
    match (has_terminal_zcode, has_desktop_zcode) {
        (true, false) => return SessionHost::ZcodeCli,
        (false, true) => return SessionHost::ZcodeDesktop,
        (true, true) => return SessionHost::Unknown,
        (false, false) => {}
    }

    if frontmost_is_zcode_desktop() {
        return SessionHost::ZcodeDesktop;
    }

    if frontmost_is_terminal() {
        return SessionHost::ZcodeCli;
    }

    if is_zcode_desktop_app_running() {
        return SessionHost::ZcodeDesktop;
    }

    SessionHost::Unknown
}

pub fn detect_zcode_session_host(cwd: &str) -> SessionHost {
    resolve_zcode_session_host(cwd, None)
}

pub(crate) fn frontmost_is_claude_desktop() -> bool {
    frontmost_app_pid().is_some_and(is_claude_desktop_app_pid)
}

pub(crate) fn frontmost_is_terminal() -> bool {
    frontmost_app_pid().is_some_and(is_terminal_pid)
}

pub(crate) fn is_claude_desktop_app_running() -> bool {
    unsafe {
        let Some(cls) = objc2::runtime::AnyClass::get(c"NSRunningApplication") else {
            return false;
        };
        for bundle_id in CLAUDE_DESKTOP_BUNDLE_IDS {
            let bundle = objc2_foundation::NSString::from_str(bundle_id);
            let apps: *mut objc2::runtime::AnyObject = objc2::msg_send![
                cls,
                runningApplicationsWithBundleIdentifier: &*bundle
            ];
            if apps.is_null() {
                continue;
            }
            let count: usize = objc2::msg_send![apps, count];
            if count > 0 {
                return true;
            }
        }
        false
    }
}

fn is_in_claude_desktop_tree(mut pid: u32) -> bool {
    for _ in 0..32 {
        if pid <= 1 {
            return false;
        }
        if is_claude_desktop_process(pid) {
            return true;
        }
        let output = match super::command_output_with_timeout(
            Command::new("ps").args(["-p", &pid.to_string(), "-o", "ppid="]),
            std::time::Duration::from_secs(2),
        ) {
            Ok(output) => output,
            Err(_) => return false,
        };
        let ppid_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        pid = match ppid_str.parse::<u32>() {
            Ok(ppid) => ppid,
            Err(_) => return false,
        };
    }
    false
}

fn pids_with_cwd(cwd: &str) -> Vec<u32> {
    let norm = cwd.trim().trim_end_matches('/');
    if norm.is_empty() || norm == "." {
        return Vec::new();
    }
    let output = match super::command_output_with_timeout(
        Command::new("/usr/sbin/lsof").args(["-n", "-P", "-d", "cwd", "+c", "0"]),
        std::time::Duration::from_secs(2),
    ) {
        Ok(output) => output,
        Err(_) => return Vec::new(),
    };
    let own_pid = std::process::id();
    let norm_prefix = format!("{norm}/");
    let text = String::from_utf8_lossy(&output.stdout);
    let mut exact_pids = Vec::new();
    let mut related_pids = Vec::new();
    for line in text.lines().skip(1) {
        let Some((pid, raw_path)) = parse_lsof_cwd_line(line) else {
            continue;
        };
        if pid == own_pid {
            continue;
        }
        let proc_cwd = raw_path.trim_end_matches('/');
        if proc_cwd == norm {
            exact_pids.push(pid);
        } else if !proc_cwd.is_empty()
            && (proc_cwd.starts_with(&norm_prefix) || norm.starts_with(&format!("{proc_cwd}/")))
        {
            related_pids.push(pid);
        }
    }
    exact_pids.extend(related_pids);
    exact_pids
}

const CLAUDE_DESKTOP_BUNDLE_IDS: &[&str] =
    &["com.anthropic.claudefordesktop", "com.anthropic.claude"];

fn is_claude_desktop_bundle(bundle: &str) -> bool {
    CLAUDE_DESKTOP_BUNDLE_IDS.contains(&bundle)
}

fn process_executable(pid: u32) -> Option<String> {
    let output = super::command_output_with_timeout(
        Command::new("ps").args(["-p", &pid.to_string(), "-o", "comm="]),
        std::time::Duration::from_secs(2),
    )
    .ok()?;
    let comm = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if comm.is_empty() {
        None
    } else {
        Some(comm)
    }
}

fn process_command_line(pid: u32) -> Option<String> {
    let output = super::command_output_with_timeout(
        Command::new("ps").args(["-p", &pid.to_string(), "-o", "args="]),
        std::time::Duration::from_secs(2),
    )
    .ok()?;
    let args = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if args.is_empty() {
        None
    } else {
        Some(args)
    }
}

fn command_line_matches_claude(command_line: &str) -> bool {
    let trimmed = command_line.trim();
    trimmed == "claude"
        || trimmed.ends_with("/claude")
        || trimmed.contains("/claude ")
        || command_line.contains("Claude.app")
        || command_line.contains("Claude Helper")
        || command_line.contains("Claude-3p/claude-code")
        || command_line.contains("claude-code")
        || command_line.contains("@anthropic/claude")
}

fn is_claude_related_process(pid: u32) -> bool {
    if is_claude_desktop_pid(pid) {
        return true;
    }
    if process_executable(pid).is_some_and(|comm| command_line_matches_claude(&comm)) {
        return true;
    }
    process_command_line(pid).is_some_and(|args| command_line_matches_claude(&args))
}

fn is_claude_desktop_process(pid: u32) -> bool {
    if find_terminal_ancestor(pid).is_some() {
        return false;
    }
    if is_claude_desktop_pid(pid) {
        return true;
    }
    if process_executable(pid).is_some_and(|comm| command_line_matches_claude(&comm)) {
        return true;
    }
    process_command_line(pid).is_some_and(|args| command_line_matches_claude(&args))
}

fn is_claude_desktop_pid(pid: u32) -> bool {
    bundle_id_for_pid(pid as i32)
        .as_deref()
        .is_some_and(is_claude_desktop_bundle)
}

fn is_terminal_pid(pid: u32) -> bool {
    find_terminal_ancestor(pid).is_some()
}

fn bundle_id_for_pid(pid: i32) -> Option<String> {
    unsafe {
        let cls = objc2::runtime::AnyClass::get(c"NSRunningApplication")?;
        let running: *mut objc2::runtime::AnyObject =
            objc2::msg_send![cls, runningApplicationWithProcessIdentifier: pid];
        if running.is_null() {
            return None;
        }
        let bundle: *mut objc2_foundation::NSString = objc2::msg_send![running, bundleIdentifier];
        if bundle.is_null() {
            return None;
        }
        Some((*bundle).to_string())
    }
}

pub fn open_in_terminal(cwd: &str) -> Result<(), String> {
    open_in_terminal_with_app(None, cwd)
}

pub fn open_in_terminal_with_app(app: Option<&AppHandle>, cwd: &str) -> Result<(), String> {
    if let Some(handle) = app {
        deactivate_atoll_app(handle);
    }
    let detected = detect_terminal_app_for_cwd(cwd).or_else(|| match app {
        Some(handle) => {
            run_on_main_thread_sync(handle, "detect terminal", detect_running_terminal_app)
                .ok()
                .flatten()
        }
        None => None,
    });
    if let Some(target_app) = detected {
        let focused = match app {
            Some(handle) => focus_macos_app(handle, &target_app, &[], true).is_ok(),
            None => run_open_app_by_name(&target_app) || activate_app_via_applescript(&target_app),
        };
        if focused {
            return Ok(());
        }
    }

    let mut cmd = Command::new("/usr/bin/open");
    cmd.args(["-a", "Terminal"]);
    let trimmed = cwd.trim();
    if !trimmed.is_empty() && trimmed != "." && std::path::Path::new(trimmed).is_dir() {
        cmd.arg(trimmed);
    }
    let status = cmd
        .status()
        .map_err(|e| format!("Failed to open Terminal: {e}"))?;
    if !status.success() {
        return Err(format!("Failed to open Terminal (status {status})"));
    }
    if let Some(handle) = app {
        let _ =
            run_on_main_thread_sync(handle, "ensure island visible", ensure_island_panel_visible);
    }
    Ok(())
}

pub(crate) fn detect_terminal_app_for_cwd(cwd: &str) -> Option<String> {
    for pid in pids_with_cwd(cwd) {
        if let Some(app) = find_terminal_ancestor(pid) {
            return Some(app);
        }
    }
    None
}

fn find_terminal_ancestor(mut pid: u32) -> Option<String> {
    for _ in 0..24 {
        if pid <= 1 {
            return None;
        }
        let output = super::command_output_with_timeout(
            Command::new("/bin/ps").args(["-p", &pid.to_string(), "-o", "ppid=,comm="]),
            std::time::Duration::from_secs(2),
        )
        .ok()?;
        let line = String::from_utf8_lossy(&output.stdout);
        let line = line.trim();
        if line.is_empty() {
            return None;
        }

        let mut parts = line.splitn(2, char::is_whitespace);
        let ppid_str = parts.next()?.trim();
        let comm = parts.next()?.trim();

        if let Some(app) = terminal_or_ide_app_from_comm(comm) {
            return Some(app);
        }

        pid = ppid_str.parse::<u32>().ok()?;
    }
    None
}

#[cfg(test)]
mod ime_overlay_tests {
    use super::ime_overlay::{
        ime_window_level, is_island_owned_window, island_window_level, should_order_island_front,
    };

    #[test]
    fn ime_candidate_level_is_above_the_island() {
        assert!(ime_window_level() > island_window_level());
    }

    #[test]
    fn skips_null_and_owned_windows() {
        assert!(is_island_owned_window(0, 10, 20));
        assert!(is_island_owned_window(10, 10, 20));
        assert!(is_island_owned_window(20, 10, 20));
        assert!(!is_island_owned_window(30, 10, 20));
        assert!(!is_island_owned_window(30, 10, 0));
    }

    #[test]
    fn orders_island_front_only_when_ime_is_idle() {
        assert!(should_order_island_front());
    }
}

#[cfg(test)]
mod main_thread_dispatch_tests {
    use super::{is_main_thread, run_on_main_thread_sync_with};

    #[test]
    fn runs_inline_without_dispatching_when_already_on_main_thread() {
        let result = run_on_main_thread_sync_with(
            true,
            "Atoll deactivation",
            || 42,
            |_| panic!("must not enqueue dispatch when already on main thread"),
        );
        assert_eq!(result, Ok(42));
    }

    #[test]
    fn dispatches_to_target_thread_when_called_from_background() {
        let caller_thread = std::thread::current().id();
        let result = run_on_main_thread_sync_with(
            false,
            "Atoll deactivation",
            move || {
                let ran_on_different_thread = std::thread::current().id() != caller_thread;
                assert!(ran_on_different_thread);
                "deactivated"
            },
            |task| {
                std::thread::spawn(task);
                Ok(())
            },
        );
        assert_eq!(result, Ok("deactivated"));
    }

    #[test]
    fn propagates_dispatch_error_without_waiting() {
        let result = run_on_main_thread_sync_with(
            false,
            "Atoll deactivation",
            || 1,
            |_| Err("Failed to dispatch Atoll deactivation: unavailable".to_string()),
        );
        assert_eq!(
            result,
            Err("Failed to dispatch Atoll deactivation: unavailable".to_string())
        );
    }

    #[test]
    fn returns_immediately_when_dispatch_channel_closes() {
        let started = std::time::Instant::now();
        let result = run_on_main_thread_sync_with(
            false,
            "Atoll deactivation",
            || 1,
            |task| {
                drop(task);
                Ok(())
            },
        );
        assert_eq!(
            result,
            Err("Atoll deactivation dispatch channel closed".to_string())
        );
        assert!(started.elapsed() < std::time::Duration::from_millis(500));
    }

    #[test]
    fn background_thread_is_not_reported_as_main_thread() {
        let spawned_is_main = std::thread::spawn(is_main_thread)
            .join()
            .expect("spawned thread should join");
        assert!(!spawned_is_main);
    }

    #[test]
    fn detects_terminal_and_ide_apps_from_comm_and_skips_atoll() {
        use super::{parse_lsof_cwd_line, terminal_or_ide_app_from_comm};

        assert_eq!(
            terminal_or_ide_app_from_comm("/Applications/Ghostty.app/Contents/MacOS/ghostty"),
            Some("Ghostty".into())
        );
        assert_eq!(
            terminal_or_ide_app_from_comm(
                "/Applications/Visual Studio Code.app/Contents/Frameworks/Code Helper (Plugin).app/Contents/MacOS/Code Helper (Plugin)"
            ),
            Some("Visual Studio Code".into())
        );
        assert_eq!(
            terminal_or_ide_app_from_comm(
                "/Applications/Antigravity.app/Contents/MacOS/Antigravity"
            ),
            Some("Antigravity".into())
        );
        assert_eq!(
            terminal_or_ide_app_from_comm("/Applications/iTerm.app/Contents/MacOS/iTerm2"),
            Some("iTerm2".into())
        );
        assert_eq!(
            terminal_or_ide_app_from_comm("/Applications/Warp.app/Contents/MacOS/stable"),
            Some("Warp".into())
        );
        assert_eq!(
            terminal_or_ide_app_from_comm("/Applications/Zed.app/Contents/MacOS/zed"),
            Some("Zed".into())
        );
        assert_eq!(
            terminal_or_ide_app_from_comm("/Applications/Cursor.app/Contents/MacOS/Cursor"),
            Some("Cursor".into())
        );
        assert_eq!(
            terminal_or_ide_app_from_comm("/Applications/Atoll.app/Contents/MacOS/atoll"),
            None
        );

        let line = "Code\\x20Helper 87542 dev cwd DIR 1,13 864 1032315 /Users/dev/My Repo";
        assert_eq!(
            parse_lsof_cwd_line(line),
            Some((87542, "/Users/dev/My Repo"))
        );
        assert_eq!(parse_lsof_cwd_line("COMMAND PID USER FD"), None);
    }
}

#[cfg(all(test, target_os = "macos"))]
mod live_probes {
    use super::*;

    #[test]
    #[ignore = "manual macOS integration probe; run with: cargo test live_probe -- --ignored --nocapture"]
    fn live_probe_session_host_detection() {
        let cwd = std::env::var("ATOLL_PROBE_CWD")
            .unwrap_or_else(|_| "/Users/yingguangshanshuo/code/Atoll".to_string());
        eprintln!("cwd: {cwd}");
        eprintln!(
            "frontmost_is_claude_desktop: {}",
            frontmost_is_claude_desktop()
        );
        eprintln!("frontmost_is_terminal: {}", frontmost_is_terminal());
        eprintln!(
            "detect_claude_session_host: {:?}",
            detect_claude_session_host(&cwd)
        );
        eprintln!(
            "detect_claude_session_host_at_hook: {:?}",
            detect_claude_session_host_at_hook(&cwd, None)
        );

        let cli_pid: u32 = std::env::var("ATOLL_PROBE_CLI_PID")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(3077);
        let desktop_pid: u32 = std::env::var("ATOLL_PROBE_DESKTOP_PID")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(88646);

        eprintln!(
            "detect_session_host_from_peer_pid(CLI {}): {:?}",
            cli_pid,
            detect_session_host_from_peer_pid(cli_pid)
        );
        eprintln!(
            "detect_session_host_from_peer_pid(Desktop {}): {:?}",
            desktop_pid,
            detect_session_host_from_peer_pid(desktop_pid)
        );

        let codex_desktop_pid: u32 = std::env::var("ATOLL_PROBE_CODEX_DESKTOP_PID")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if codex_desktop_pid > 0 {
            eprintln!(
                "detect_codex_session_host_from_peer_pid(Desktop {}): {:?}",
                codex_desktop_pid,
                detect_codex_session_host_from_peer_pid(codex_desktop_pid)
            );
        }
        eprintln!(
            "detect_codex_session_host: {:?}",
            detect_codex_session_host(&cwd)
        );
        eprintln!(
            "detect_codex_session_host_at_hook: {:?}",
            detect_codex_session_host_at_hook(&cwd, None)
        );
    }
}

/// Reveal a pending approval when Atoll becomes the active app — clicking its
/// macOS notification or the dock icon activates the app, which is how
/// notify-mode "click the notification to jump" reaches the island.
mod activation_observer {
    use std::sync::OnceLock;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, NSObject};
    use objc2::{define_class, msg_send, ClassType};
    use objc2_foundation::NSString;
    use tauri::AppHandle;

    static ACTIVATION_APP: OnceLock<AppHandle> = OnceLock::new();

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "AtollActivationObserver"]
        struct AtollActivationObserver;

        impl AtollActivationObserver {
            #[unsafe(method(atollAppDidBecomeActive:))]
            fn atoll_app_did_become_active(&self, _notification: Option<&AnyObject>) {
                if let Some(app) = ACTIVATION_APP.get() {
                    crate::handle_island_reveal_request(app);
                }
            }
        }
    );

    pub fn start(app: AppHandle) {
        let _ = ACTIVATION_APP.set(app);
        static OBSERVER: OnceLock<Retained<AtollActivationObserver>> = OnceLock::new();
        OBSERVER.get_or_init(|| unsafe {
            let observer: Retained<AtollActivationObserver> =
                msg_send![AtollActivationObserver::class(), new];
            let Some(center_class) = AnyClass::get(c"NSNotificationCenter") else {
                return observer;
            };
            let center: *mut AnyObject = msg_send![center_class, defaultCenter];
            if center.is_null() {
                return observer;
            }
            let selector = objc2::sel!(atollAppDidBecomeActive:);
            let ns_name = NSString::from_str("NSApplicationDidBecomeActiveNotification");
            let _: () = msg_send![
                center,
                addObserver: &*observer,
                selector: selector,
                name: &*ns_name,
                object: std::ptr::null_mut::<AnyObject>()
            ];
            observer
        });
    }
}

/// Watch for Atoll becoming the active application (notification click, dock
/// click, Cmd-Tab) so notify-mode pending approvals surface on reveal.
pub fn start_activation_observer(app: AppHandle) {
    activation_observer::start(app);
}

// ─── Native drag-out of staged files ───────────────────────────────────────

mod staged_drag {
    use objc2::rc::Retained;
    use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{define_class, msg_send, ClassType, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSApplication, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession,
        NSDraggingSource, NSEventType, NSPasteboardWriting, NSWindow, NSWorkspace,
    };
    use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString, NSURL};
    use tauri::WebviewWindow;

    // Pasteboard-writing drag source: copies the staged file (never moves).
    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "AtollStagedDragSource"]
        struct StagedDragSource;

        unsafe impl NSObjectProtocol for StagedDragSource {}

        unsafe impl NSDraggingSource for StagedDragSource {
            #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
            fn dragging_session_source_operation_mask_for_dragging_context(
                &self,
                _session: &NSDraggingSession,
                _context: NSDraggingContext,
            ) -> NSDragOperation {
                NSDragOperation::Copy
            }
        }
    );

    /// Begin a native drag of `path` out of the island. Runs on the main
    /// thread (sync commands do): the drag session hijacks the mouse-dragged
    /// event stream that is still in flight from the row gesture, so the drop
    /// must be requested while the left button is held. Returns false when no
    /// usable event anchors the session — the frontend then stays silent and
    /// the clipboard button remains the fallback.
    pub fn begin_drag_out(window: &WebviewWindow, paths: &[String]) -> bool {
        if paths.is_empty() {
            return false;
        }
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        // The WKWebView lives in the floating NSPanel (promote_to_floating_panel
        // moved it there); the Tauri NSWindow is a content-less shell that
        // permanently ignores mouse events, so a drag session must anchor to
        // the panel's content view or the system routes the drop wrong.
        let panel_ptr = super::panel_store::get_raw();
        let anchor: &NSWindow = if !panel_ptr.is_null() {
            // SAFETY: panel_store holds the retained NSPanel created on the
            // main thread at startup; it outlives every drag.
            unsafe { &*(panel_ptr.cast::<NSWindow>()) }
        } else {
            let Ok(ns_window_ptr) = window.ns_window() else {
                return false;
            };
            if ns_window_ptr.is_null() {
                return false;
            }
            // SAFETY: ns_window is a valid Tauri-owned NSWindow pointer.
            unsafe { &*(ns_window_ptr.cast::<NSWindow>()) }
        };
        let Some(content_view) = anchor.contentView() else {
            return false;
        };
        let app = NSApplication::sharedApplication(mtm);
        let Some(event) = app.currentEvent() else {
            return false;
        };
        // A drag session must be anchored to the live mouse-down/dragged
        // event; anything else (synthesized IPC events, key events) cannot
        // carry it.
        if !matches!(
            event.r#type(),
            NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged
        ) {
            return false;
        }

        let location = event.locationInWindow();
        let mut items = Vec::new();
        for path in paths {
            let path_ns = NSString::from_str(path);
            let url = NSURL::fileURLWithPath(&path_ns);
            // SAFETY: NSURL conforms to NSPasteboardWriting in AppKit.
            let writer: Retained<ProtocolObject<dyn NSPasteboardWriting>> =
                unsafe { Retained::cast_unchecked(url) };
            let item =
                NSDraggingItem::initWithPasteboardWriter(mtm.alloc::<NSDraggingItem>(), &writer);
            let icon = NSWorkspace::sharedWorkspace().iconForFile(&path_ns);
            // SAFETY: contents must be a valid image object; the workspace icon is.
            unsafe {
                item.setDraggingFrame_contents(
                    NSRect::new(
                        NSPoint::new(location.x - 16.0, location.y - 16.0),
                        NSSize::new(32.0, 32.0),
                    ),
                    Some(&icon),
                );
            }
            items.push(item);
        }
        let items = NSArray::from_retained_slice(&items);
        // SAFETY: +new is a plain NSObject constructor; we are on the main
        // thread, which this MainThreadOnly class requires.
        let source: Retained<StagedDragSource> =
            unsafe { msg_send![StagedDragSource::class(), new] };
        let source = ProtocolObject::from_retained(source);
        content_view.beginDraggingSessionWithItems_event_source(&items, &event, &source);
        true
    }
}

/// Begin a native drag of staged files (see `staged_drag::begin_drag_out`).
pub fn begin_staged_files_drag(window: &WebviewWindow, paths: &[String]) -> bool {
    staged_drag::begin_drag_out(window, paths)
}
