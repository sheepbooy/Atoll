//! Island window management: presentation modes (micro/compact/dormant/
//! expanded), native window sizing and animation, hover monitoring, island
//! reveal/exit, and approval notifications.

use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::json;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalSize, State};

use super::*;

#[tauri::command]
pub(crate) fn uses_micro_island() -> bool {
    cfg!(target_os = "windows")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WindowsPetSettings {
    size: crate::windows_pet::PetSize,
    snap_to_edge: bool,
    position: Option<crate::windows_pet::PetPosition>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WindowsPetDragOrigin {
    window_x: f64,
    window_y: f64,
    cursor_x: f64,
    cursor_y: f64,
    expanded: bool,
}

fn current_windows_pet_settings(state: &AppState) -> WindowsPetSettings {
    WindowsPetSettings {
        size: *lock_state(&state.windows_pet_size),
        snap_to_edge: *lock_state(&state.windows_pet_snap_to_edge),
        position: *lock_state(&state.windows_pet_position),
    }
}

#[cfg(target_os = "windows")]
fn refresh_windows_pet_home(
    window: &tauri::WebviewWindow,
    state: &AppState,
) -> Result<(), String> {
    let preferred = lock_state(&state.preferred_monitor).clone();
    let Some(monitor) = resolve_island_monitor(window, preferred.as_deref()) else {
        return Ok(());
    };
    let pet = crate::windows_pet::PetAnchor::for_monitor(
        &monitor,
        *lock_state(&state.windows_pet_position),
        *lock_state(&state.windows_pet_size),
        *lock_state(&state.windows_pet_snap_to_edge),
    );
    if let Some(home) = lock_state(&state.home_bounds).as_mut() {
        home.pet_anchor = Some(pet);
        home.compact_size = PhysicalSize::new(
            (COMPACT_WINDOW_WIDTH * pet.work.scale_factor).round() as u32,
            (pet.pet_size * pet.work.scale_factor).round() as u32,
        );
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn snap_windows_pet_to_anchor(
    window: &tauri::WebviewWindow,
    state: &AppState,
) -> Result<(), String> {
    refresh_windows_pet_home(window, state)?;
    let generation = state.presentation_generation.fetch_add(1, Ordering::SeqCst) + 1;
    state.shape_pulse_generation.fetch_add(1, Ordering::SeqCst);
    let pet_side = lock_state(&state.windows_pet_size).logical_size();
    let is_expanded = platform::is_pet_expanded();
    let home = *lock_state(&state.home_bounds);
    let frame_window = window.clone();
    let guard = Arc::clone(&state.presentation_generation);
    window
        .run_on_main_thread(move || {
            if guard.load(Ordering::SeqCst) != generation {
                return;
            }
            if let Some(home) = home {
                if let Some(pet) = home.pet_anchor {
                    let size = if is_expanded {
                        pet.clamp_size(home.pet_requested_size.unwrap_or_else(|| {
                            frame_window
                                .outer_size()
                                .map(|s| s.to_logical::<f64>(pet.work.scale_factor))
                                .unwrap_or(LogicalSize::new(
                                    EXPANDED_WINDOW_WIDTH,
                                    EXPANDED_WINDOW_HEIGHT,
                                ))
                        }))
                    } else {
                        pet.clamp_size(LogicalSize::new(pet_side, pet_side))
                    };
                    let mode = if is_expanded {
                        IslandWindowMode::Expanded
                    } else {
                        IslandWindowMode::Micro
                    };
                    let _ = platform::set_island_window_frame_now(
                        &frame_window,
                        pet.position_for_mode(mode, size),
                        size,
                        pet.work.scale_factor,
                        home,
                        None,
                    );
                }
            }
        })
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn get_windows_pet_settings(state: State<'_, AppState>) -> WindowsPetSettings {
    current_windows_pet_settings(&state)
}

fn apply_windows_pet_size_inner(
    app: &AppHandle,
    size: crate::windows_pet::PetSize,
) -> Result<WindowsPetSettings, String> {
    let state = app.state::<AppState>();
    *lock_state(&state.windows_pet_size) = size;
    persist_windows_pet_size(size);
    #[cfg(target_os = "windows")]
    if let Some(window) = app.get_webview_window("main") {
        let side = size.logical_size();
        if let Some(home) = lock_state(&state.home_bounds).as_mut() {
            if !platform::is_pet_expanded() {
                home.pet_requested_size = Some(LogicalSize::new(side, side));
            }
        }
        snap_windows_pet_to_anchor(&window, &state)?;
    }
    let settings = current_windows_pet_settings(&state);
    let _ = app.emit("windows-pet-settings-changed", &settings);
    Ok(settings)
}

#[tauri::command]
pub(crate) fn set_windows_pet_size(
    app: AppHandle,
    size: crate::windows_pet::PetSize,
) -> Result<WindowsPetSettings, String> {
    apply_windows_pet_size_inner(&app, size)
}

fn apply_windows_pet_snap_inner(
    app: &AppHandle,
    enabled: bool,
) -> Result<WindowsPetSettings, String> {
    let state = app.state::<AppState>();
    *lock_state(&state.windows_pet_snap_to_edge) = enabled;
    persist_windows_pet_snap_to_edge(enabled);
    #[cfg(target_os = "windows")]
    if let Some(window) = app.get_webview_window("main") {
        let _ = refresh_windows_pet_home(&window, &state);
    }
    let settings = current_windows_pet_settings(&state);
    let _ = app.emit("windows-pet-settings-changed", &settings);
    Ok(settings)
}

#[tauri::command]
pub(crate) fn set_windows_pet_snap_to_edge(
    app: AppHandle,
    enabled: bool,
) -> Result<WindowsPetSettings, String> {
    apply_windows_pet_snap_inner(&app, enabled)
}

pub(crate) fn reset_windows_pet_position_inner(app: &AppHandle) -> WindowsPetSettings {
    let state = app.state::<AppState>();
    *lock_state(&state.windows_pet_position) = None;
    persist_windows_pet_position(None);
    #[cfg(target_os = "windows")]
    if let Some(window) = app.get_webview_window("main") {
        let _ = snap_windows_pet_to_anchor(&window, &state);
    }
    let settings = current_windows_pet_settings(&state);
    let _ = app.emit("windows-pet-settings-changed", &settings);
    settings
}

#[tauri::command]
pub(crate) fn reset_windows_pet_position(app: AppHandle) -> WindowsPetSettings {
    reset_windows_pet_position_inner(&app)
}

#[tauri::command]
pub(crate) fn get_windows_pet_drag_origin(app: AppHandle) -> Result<WindowsPetDragOrigin, String> {
    let window = app
        .get_webview_window("main")
        .ok_or("island window unavailable")?;
    let window_pos = window.outer_position().map_err(|e| e.to_string())?;
    let cursor = window.cursor_position().map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    let expanded = platform::is_pet_expanded();
    #[cfg(not(target_os = "windows"))]
    let expanded = false;
    Ok(WindowsPetDragOrigin {
        window_x: window_pos.x as f64,
        window_y: window_pos.y as f64,
        cursor_x: cursor.x,
        cursor_y: cursor.y,
        expanded,
    })
}

#[tauri::command]
pub(crate) fn move_windows_pet_window(
    app: AppHandle,
    state: State<'_, AppState>,
    origin: WindowsPetDragOrigin,
    persist: bool,
) -> Result<crate::windows_pet::PetPosition, String> {
    if !origin.window_x.is_finite()
        || !origin.window_y.is_finite()
        || !origin.cursor_x.is_finite()
        || !origin.cursor_y.is_finite()
    {
        return Err("invalid drag origin".into());
    }
    if !cfg!(target_os = "windows") {
        return Err("pet positioning is Windows-only".into());
    }
    let window = app
        .get_webview_window("main")
        .ok_or("island window unavailable")?;
    let cursor = window.cursor_position().map_err(|e| e.to_string())?;
    let desired_x = origin.window_x + (cursor.x - origin.cursor_x);
    let desired_y = origin.window_y + (cursor.y - origin.cursor_y);

    let monitors = window.available_monitors().map_err(|e| e.to_string())?;
    let areas: Vec<crate::windows_pet::WorkAreaRect> = monitors
        .iter()
        .map(crate::windows_pet::WorkAreaRect::from_monitor)
        .collect();
    let target_idx = crate::windows_pet::select_best_work_area_index(&areas, cursor.x, cursor.y)
        .ok_or("no monitor available")?;
    let target_monitor = &monitors[target_idx];
    let pet_size = *lock_state(&state.windows_pet_size);
    let snap_to_edge = *lock_state(&state.windows_pet_snap_to_edge);
    let saved_pos = *lock_state(&state.windows_pet_position);
    let mut pet =
        crate::windows_pet::PetAnchor::for_monitor(target_monitor, saved_pos, pet_size, snap_to_edge);
    let previous_home = *lock_state(&state.home_bounds);
    let current_size = previous_home
        .and_then(|home| home.pet_requested_size)
        .unwrap_or_else(|| {
            if origin.expanded {
                LogicalSize::new(EXPANDED_WINDOW_WIDTH, EXPANDED_WINDOW_HEIGHT)
            } else {
                LogicalSize::new(pet.pet_size, pet.pet_size)
            }
        });
    let clamped_size = pet.clamp_size(current_size);
    let (new_pos, logical_pos) = pet.position_from_physical_window_top_left(
        desired_x,
        desired_y,
        clamped_size,
        origin.expanded,
        persist,
    );
    pet.pos = new_pos;
    *lock_state(&state.windows_pet_position) = Some(new_pos);

    if let Some(home) = lock_state(&state.home_bounds).as_mut() {
        home.pet_anchor = Some(pet);
        home.pet_requested_size = Some(current_size);
        home.compact_size = PhysicalSize::new(
            (COMPACT_WINDOW_WIDTH * pet.work.scale_factor).round() as u32,
            (pet.pet_size * pet.work.scale_factor).round() as u32,
        );
    }

    state.shape_pulse_generation.fetch_add(1, Ordering::SeqCst);
    let generation = state.presentation_generation.fetch_add(1, Ordering::SeqCst) + 1;
    let home = *lock_state(&state.home_bounds);
    let frame_window = window.clone();
    let guard = Arc::clone(&state.presentation_generation);
    window
        .run_on_main_thread(move || {
            if guard.load(Ordering::SeqCst) != generation {
                return;
            }
            if let Some(home) = home {
                let _ = platform::set_island_window_frame_now(
                    &frame_window,
                    logical_pos,
                    clamped_size,
                    pet.work.scale_factor,
                    home,
                    None,
                );
            }
        })
        .map_err(|e| e.to_string())?;

    if persist {
        persist_windows_pet_position(Some(new_pos));
        if let Some(target_name) = target_monitor.name() {
            let current_pref = lock_state(&state.preferred_monitor).clone();
            if current_pref.as_deref() != Some(target_name.as_str()) {
                *lock_state(&state.preferred_monitor) = Some(target_name.clone());
                persist_preferred_monitor_name(Some(target_name));
            }
        }
    }
    Ok(new_pos)
}

#[tauri::command]
pub(crate) fn set_windows_pet_dragging(app: AppHandle, dragging: bool) {
    if let Some(window) = app.get_webview_window("main") {
        platform::set_pet_dragging(&window, dragging);
    }
}

#[tauri::command]
pub(crate) fn set_windows_pet_badge_state(state: State<'_, AppState>, has_reminders: bool) {
    state
        .windows_pet_has_reminders
        .store(has_reminders, Ordering::Relaxed);
}

#[tauri::command]
pub(crate) fn show_windows_pet_context_menu(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, state);
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    {
        use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
        let window = app
            .get_webview_window("main")
            .ok_or("island window unavailable")?;
        let is_zh = lock_state(&state.notification_language).as_str() == "zh-CN";
        let current_size = *lock_state(&state.windows_pet_size);
        let snap_enabled = *lock_state(&state.windows_pet_snap_to_edge);

        let open_item = MenuItem::with_id(
            &app,
            "pet:open",
            if is_zh { "打开 Atoll" } else { "Open Atoll" },
            true,
            None::<&str>,
        )
        .map_err(|e| e.to_string())?;
        let size_small = CheckMenuItem::with_id(
            &app,
            "pet:size:small",
            if is_zh { "小 (76px)" } else { "Small (76px)" },
            true,
            current_size == crate::windows_pet::PetSize::Small,
            None::<&str>,
        )
        .map_err(|e| e.to_string())?;
        let size_medium = CheckMenuItem::with_id(
            &app,
            "pet:size:medium",
            if is_zh { "中 (96px)" } else { "Medium (96px)" },
            true,
            current_size == crate::windows_pet::PetSize::Medium,
            None::<&str>,
        )
        .map_err(|e| e.to_string())?;
        let size_large = CheckMenuItem::with_id(
            &app,
            "pet:size:large",
            if is_zh { "大 (120px)" } else { "Large (120px)" },
            true,
            current_size == crate::windows_pet::PetSize::Large,
            None::<&str>,
        )
        .map_err(|e| e.to_string())?;
        let size_menu = Submenu::with_items(
            &app,
            if is_zh { "宠物大小" } else { "Pet size" },
            true,
            &[&size_small, &size_medium, &size_large],
        )
        .map_err(|e| e.to_string())?;
        let snap_item = CheckMenuItem::with_id(
            &app,
            "pet:snap:toggle",
            if is_zh { "吸附屏幕边缘" } else { "Snap to screen edges" },
            true,
            snap_enabled,
            None::<&str>,
        )
        .map_err(|e| e.to_string())?;
        let reset_item = MenuItem::with_id(
            &app,
            "pet:reset",
            if is_zh { "重置宠物位置" } else { "Reset pet position" },
            true,
            None::<&str>,
        )
        .map_err(|e| e.to_string())?;
        let quit_item = MenuItem::with_id(
            &app,
            "pet:quit",
            if is_zh { "退出 Atoll" } else { "Quit Atoll" },
            true,
            None::<&str>,
        )
        .map_err(|e| e.to_string())?;
        let sep1 = PredefinedMenuItem::separator(&app).map_err(|e| e.to_string())?;
        let sep2 = PredefinedMenuItem::separator(&app).map_err(|e| e.to_string())?;
        let menu = Menu::with_items(
            &app,
            &[
                &open_item,
                &sep1,
                &size_menu,
                &snap_item,
                &reset_item,
                &sep2,
                &quit_item,
            ],
        )
        .map_err(|e| e.to_string())?;

        let popup_window = window.clone();
        window
            .run_on_main_thread(move || {
                platform::show_context_menu_above_island(&popup_window, &menu);
            })
            .map_err(|e| e.to_string())
    }
}

pub(crate) fn handle_windows_pet_menu_event(app: &AppHandle, id: &str) {
    match id {
        "pet:open" => show_main_window(app),
        "pet:size:small" => {
            let _ = apply_windows_pet_size_inner(app, crate::windows_pet::PetSize::Small);
        }
        "pet:size:medium" => {
            let _ = apply_windows_pet_size_inner(app, crate::windows_pet::PetSize::Medium);
        }
        "pet:size:large" => {
            let _ = apply_windows_pet_size_inner(app, crate::windows_pet::PetSize::Large);
        }
        "pet:snap:toggle" => {
            let next = !*lock_state(&app.state::<AppState>().windows_pet_snap_to_edge);
            let _ = apply_windows_pet_snap_inner(app, next);
        }
        "pet:reset" => {
            reset_windows_pet_position_inner(app);
        }
        "pet:quit" => exit_atoll(app),
        _ => {}
    }
}
#[tauri::command]
pub(crate) async fn set_island_presentation(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: IslandWindowMode,
    compact_width: Option<f64>,
    compact_left_width: Option<f64>,
    expanded_wing_left: Option<f64>,
    expanded_wing_right: Option<f64>,
    expanded_idle: Option<bool>,
    expanded_plan: Option<bool>,
    expanded_settings: Option<bool>,
    panel_height: Option<f64>,
    animate: Option<bool>,
    snap: Option<bool>,
    duration_ms: Option<u64>,
    transition_id: Option<u64>,
) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };

    store_island_layout_metrics(
        &state,
        mode,
        compact_width,
        compact_left_width,
        expanded_wing_left,
        expanded_wing_right,
    )?;
    // Metrics-only calls must remain non-presentational under reduced motion.
    if animate == Some(false) && snap != Some(true) {
        return Ok(());
    }
    let generation = state.presentation_generation.fetch_add(1, Ordering::SeqCst) + 1;
    let presentation_generation = Arc::clone(&state.presentation_generation);
    // Reduced-motion users get the snap path: no per-frame window resizing,
    // the island jumps straight to its target presentation.
    state.shape_pulse_generation.fetch_add(1, Ordering::SeqCst);
    let transition_id = transition_id.unwrap_or(0);
    let panel_height = expanded_settings.unwrap_or(false).then(|| {
        panel_height
            .filter(|n| n.is_finite())
            .unwrap_or(EXPANDED_SETTINGS_WINDOW_HEIGHT)
            .clamp(420.0, 900.0)
    });
    let reduced_motion = platform::prefers_reduced_motion();
    if animate == Some(false) || reduced_motion {
        if snap == Some(true) || reduced_motion {
            let saved_compact_width = *state
                .compact_width
                .lock()
                .map_err(|error| error.to_string())?;
            let presentation_width =
                resolve_presentation_width(mode, compact_width, saved_compact_width);
            let compact_left_width = *state
                .compact_left_width
                .lock()
                .map_err(|error| error.to_string())?;
            let expanded_wings = (
                *state
                    .expanded_wing_left
                    .lock()
                    .map_err(|error| error.to_string())?,
                *state
                    .expanded_wing_right
                    .lock()
                    .map_err(|error| error.to_string())?,
            );
            let expanded_idle = expanded_idle.unwrap_or(false);
            let expanded_plan = expanded_plan.unwrap_or(false);
            // apply_island_window_mode touches AppKit; must run on the main thread.
            let preferred_monitor = state
                .preferred_monitor
                .lock()
                .map_err(|error| error.to_string())?
                .clone();
            let (sync_tx, sync_rx) =
                std::sync::mpsc::sync_channel::<Result<Option<HomeWindowBounds>, String>>(1);
            let frame_window = window.clone();
            let frame_generation = Arc::clone(&presentation_generation);
            window
                .run_on_main_thread(move || {
                    if frame_generation.load(Ordering::SeqCst) != generation {
                        let _ = sync_tx.send(Ok(None));
                        return;
                    }
                    let result = apply_island_window_mode(
                        &frame_window,
                        preferred_monitor.as_deref(),
                        mode,
                        presentation_width,
                        compact_left_width,
                        expanded_idle,
                        expanded_plan,
                        panel_height,
                        expanded_wings,
                    )
                    .map_err(|error| error.to_string());
                    let _ = sync_tx.send(result);
                })
                .map_err(|error| error.to_string())?;
            let home = sync_rx
                .recv_timeout(Duration::from_secs(2))
                .map_err(|error| format!("main-thread presentation timed out: {error}"))??;
            if presentation_generation.load(Ordering::SeqCst) != generation {
                return Ok(());
            }
            lock_state(&state.island_motion_state).reset();
            if let Some(home) = home {
                if let Ok(mut home_bounds) = state.home_bounds.lock() {
                    *home_bounds = Some(home);
                }
                // A snap can land on a different display than startup did, so
                // keep the notch metrics in sync with the new home.
                if let Ok(mut notch_metrics) = state.notch_metrics.lock() {
                    *notch_metrics = home.notch;
                }
            }
            #[cfg(target_os = "windows")]
            let pet_origin = if matches!(mode, IslandWindowMode::Expanded) {
                let region_window = window.clone();
                let region_gen = Arc::clone(&presentation_generation);
                let _ = window.run_on_main_thread(move || {
                    if region_gen.load(Ordering::SeqCst) == generation
                        && platform::is_pet_expanded()
                    {
                        platform::apply_expanded_round_region(&region_window);
                    }
                });
                home.and_then(|h| {
                    h.pet_anchor
                        .map(|pet| pet.pet_origin_in_panel(h.pet_requested_size.unwrap_or(
                            LogicalSize::new(EXPANDED_WINDOW_WIDTH, EXPANDED_WINDOW_HEIGHT),
                        )))
                })
            } else {
                None
            };
            #[cfg(not(target_os = "windows"))]
            let pet_origin: Option<(f64, f64)> = None;
            // The presentation has been applied synchronously; let the frontend
            // settle its phase immediately instead of waiting on the 2s fallback.
            // Note: the outer `animate: false, snap: false` path (fire-and-forget
            // metrics update) intentionally skips this emit — callers wanting a
            // settled event must pass `snap: true`.
            let settled_payload = match pet_origin {
                Some((ox, oy)) => {
                    json!({ "mode": mode, "transitionId": transition_id, "petOriginX": ox, "petOriginY": oy })
                }
                None => json!({ "mode": mode, "transitionId": transition_id }),
            };
            let _ = app.emit("island-presentation-settled", settled_payload);
        }
        return Ok(());
    }

    let saved_compact_width = *state
        .compact_width
        .lock()
        .map_err(|error| error.to_string())?;
    let presentation_width = resolve_presentation_width(mode, compact_width, saved_compact_width);
    let compact_left_width = *state
        .compact_left_width
        .lock()
        .map_err(|error| error.to_string())?;
    let expanded_wings = (
        *state
            .expanded_wing_left
            .lock()
            .map_err(|error| error.to_string())?,
        *state
            .expanded_wing_right
            .lock()
            .map_err(|error| error.to_string())?,
    );
    #[cfg(target_os = "windows")]
    {
        refresh_windows_pet_home(&window, &state)?;
        if let Some(home) = lock_state(&state.home_bounds).as_mut() {
            let effective_width = if matches!(mode, IslandWindowMode::Micro) {
                compact_width.unwrap_or_else(|| lock_state(&state.windows_pet_size).logical_size())
            } else {
                presentation_width
            };
            home.pet_requested_size = Some(island_window_logical_size(
                mode,
                effective_width,
                NotchMetrics::default(),
                expanded_idle.unwrap_or(false),
                expanded_plan.unwrap_or(false),
                panel_height,
                expanded_wings,
            ));
        }
    }
    let home_bounds = *state
        .home_bounds
        .lock()
        .map_err(|error| error.to_string())?;
    let notch_metrics = *state
        .notch_metrics
        .lock()
        .map_err(|error| error.to_string())?;
    let expanded_idle = expanded_idle.unwrap_or(false);
    let expanded_plan = expanded_plan.unwrap_or(false);

    let motion_state = Arc::clone(&state.island_motion_state);
    let duration_override = duration_ms
        .filter(|&ms| ms > 0)
        .map(|ms| resolve_animation_duration(Some(ms)));

    tauri::async_runtime::spawn_blocking(move || {
        animate_island_window_mode(
            &window,
            mode,
            generation,
            &presentation_generation,
            &motion_state,
            home_bounds,
            notch_metrics,
            presentation_width,
            compact_left_width,
            expanded_wings,
            expanded_idle,
            expanded_plan,
            panel_height,
            duration_override,
            transition_id,
        )
        .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) fn update_island_layout_metrics(
    state: State<'_, AppState>,
    compact_width: Option<f64>,
    compact_left_width: Option<f64>,
    expanded_wing_left: Option<f64>,
    expanded_wing_right: Option<f64>,
) -> Result<(), String> {
    store_island_layout_metrics(
        &state,
        IslandWindowMode::Compact,
        compact_width,
        compact_left_width,
        expanded_wing_left,
        expanded_wing_right,
    )
}

fn store_island_layout_metrics(
    state: &AppState,
    mode: IslandWindowMode,
    compact_width: Option<f64>,
    compact_left_width: Option<f64>,
    expanded_wing_left: Option<f64>,
    expanded_wing_right: Option<f64>,
) -> Result<(), String> {
    if let Some(width) = compact_width {
        if should_persist_compact_width(mode) {
            let mut saved_width = state
                .compact_width
                .lock()
                .map_err(|error| error.to_string())?;
            *saved_width = sanitize_compact_width(width);
        }
    }

    if let Some(left_width) = compact_left_width {
        let mut saved_left = state
            .compact_left_width
            .lock()
            .map_err(|error| error.to_string())?;
        *saved_left = if left_width.is_finite() {
            left_width.max(0.0)
        } else {
            0.0
        };
    }

    // Expanded header wing widths measured by the webview (notched displays);
    // clamp and persist so the next apply/animate sizes the wings to the
    // actual header content instead of the fallback.
    if let Some(left) = expanded_wing_left {
        if left.is_finite() {
            let mut stored = state
                .expanded_wing_left
                .lock()
                .map_err(|error| error.to_string())?;
            *stored = left.clamp(EXPANDED_WING_MIN_WIDTH, EXPANDED_WING_MAX_WIDTH);
        }
    }
    if let Some(right) = expanded_wing_right {
        if right.is_finite() {
            let mut stored = state
                .expanded_wing_right
                .lock()
                .map_err(|error| error.to_string())?;
            *stored = right.clamp(EXPANDED_WING_MIN_WIDTH, EXPANDED_WING_MAX_WIDTH);
        }
    }

    Ok(())
}

/// Per-call animation length: the frontend shortens the native resize for
/// file-drag expansions so the drop target is large quickly and the main
/// thread stays responsive to WKWebView drag updates (the system suppresses
/// its top-edge Mission Control trigger only while a drag destination under
/// the cursor answers promptly).
pub(crate) fn resolve_animation_duration(duration_ms: Option<u64>) -> Duration {
    match duration_ms {
        Some(ms) if ms > 0 => Duration::from_millis(ms.min(2000)),
        _ => WINDOW_ANIMATION_DURATION,
    }
}

/// Top-left target for a cosmetic shape pulse. The top edge never moves: the
/// island hangs from the physical screen top, and growing upward would push
/// the capsule into the off-screen camera-housing band. Notched collapsed
/// capsules (compact/dormant) also keep their left edge — the notch sits at a
/// fixed offset from it — so width changes extend the right wing only; the
/// screen-centered expanded window pulses around its center. Non-notched
/// pulses stay horizontally centered.
pub(crate) fn pulse_target_position(
    start_position: LogicalPosition<f64>,
    start_size: LogicalSize<f64>,
    target_size: LogicalSize<f64>,
    notch: NotchMetrics,
) -> LogicalPosition<f64> {
    let collapsed = start_size.height <= collapsed_band_height(&notch) + 1.0;
    let x = if notch.has_notch && collapsed {
        start_position.x
    } else {
        start_position.x - (target_size.width - start_size.width) / 2.0
    };
    LogicalPosition::new(x, start_position.y)
}

/// Cosmetic island shape pulse: grow/shrink the window by `width_delta` x
/// `height_delta` logical points — spring out over `out_ms`, ease back over
/// `back_ms` — always returning to the live base frame. Purely visual: no
/// presentation state changes, no settled event. This is what lets the
/// island itself "swallow" ( gulp taller ) and "squeeze" during the
/// file-station eat/spit choreography, because CSS cannot grow the island
/// past the window bounds (the content view masks to the window frame).
#[tauri::command]
pub(crate) fn pulse_island_shape(
    app: AppHandle,
    state: State<'_, AppState>,
    width_delta: Option<f64>,
    height_delta: Option<f64>,
    out_ms: Option<u64>,
    back_ms: Option<u64>,
) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    // Reduced motion: no cosmetic window motion at all.
    if platform::prefers_reduced_motion() {
        return Ok(());
    }
    let width_delta = width_delta.unwrap_or(0.0);
    let height_delta = height_delta.unwrap_or(0.0);
    if !width_delta.is_finite() || !height_delta.is_finite() {
        return Ok(());
    }
    if width_delta == 0.0 && height_delta == 0.0 {
        return Ok(());
    }
    let out = Duration::from_millis(out_ms.unwrap_or(160).clamp(60, 600));
    let back = Duration::from_millis(back_ms.unwrap_or(240).clamp(60, 900));

    // A new pulse — or any presentation change, which bumps this counter in
    // set_island_presentation — supersedes the one in flight.
    let generation = state.shape_pulse_generation.fetch_add(1, Ordering::SeqCst) + 1;
    let shape_pulse_generation = Arc::clone(&state.shape_pulse_generation);
    let presentation_generation = Arc::clone(&state.presentation_generation);
    let presentation_generation_at_start = presentation_generation.load(Ordering::SeqCst);
    let home_bounds = *state
        .home_bounds
        .lock()
        .map_err(|error| error.to_string())?;

    // Fire-and-forget: the caller keeps choreographing while the pulse runs.
    tauri::async_runtime::spawn_blocking(move || {
        let _ = animate_island_shape_pulse(
            &window,
            generation,
            &shape_pulse_generation,
            &presentation_generation,
            presentation_generation_at_start,
            home_bounds,
            width_delta,
            height_delta,
            out,
            back,
        );
    });
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn animate_island_shape_pulse(
    window: &tauri::WebviewWindow,
    generation: u64,
    shape_pulse_generation: &Arc<AtomicU64>,
    presentation_generation: &Arc<AtomicU64>,
    presentation_generation_at_start: u64,
    home_bounds: Option<HomeWindowBounds>,
    width_delta: f64,
    height_delta: f64,
    out: Duration,
    back: Duration,
) -> tauri::Result<()> {
    let scale_factor = home_bounds
        .map(|home| home.compact_size.width as f64 / COMPACT_WINDOW_WIDTH)
        .unwrap_or_else(|| window.scale_factor().unwrap_or(1.0));
    let start_position = window.outer_position()?.to_logical::<f64>(scale_factor);
    let start_size = window.outer_size()?.to_logical::<f64>(scale_factor);
    // Floor the target so a negative pulse can never collapse the window to
    // nonsense.
    let target_size = LogicalSize::new(
        (start_size.width + width_delta).max(80.0),
        (start_size.height + height_delta).max(20.0),
    );
    let target_position = pulse_target_position(
        start_position,
        start_size,
        target_size,
        home_bounds.map(|home| home.notch).unwrap_or_default(),
    );
    let _target_position = home_bounds
        .and_then(|home| home.pet_anchor)
        .map(|pet| pet.pulse_position(start_position, start_size, target_size))
        .unwrap_or(target_position);
    let animation_frame = platform::display_animation_frame_interval(window);
    let notch = home_bounds.map(|home| home.notch).unwrap_or_default();
    let collapsed_height = home_bounds
        .and_then(|home| home.pet_anchor.map(|pet| pet.pet_size))
        .unwrap_or_else(|| collapsed_band_height(&notch));
    let corner_ref = Some(if start_size.height <= collapsed_height + 1.0 {
        EXPANDED_WINDOW_HEIGHT
    } else {
        start_size.height
    });
    let (pulse_params, vel_per_unit) = crate::spring::pulse_impulse_params(out.as_secs_f64(), 0.76);
    let w_axis = crate::spring::SpringAxis {
        value: start_size.width,
        velocity: (target_size.width - start_size.width) * vel_per_unit,
    };
    let h_axis = crate::spring::SpringAxis {
        value: start_size.height,
        velocity: (target_size.height - start_size.height) * vel_per_unit,
    };
    let max_secs = ((out + back).as_secs_f64() * 1.6).clamp(0.45, 2.0);
    let started_at = Instant::now();
    let mut next_frame_at = started_at;
    let mut reduced_motion = platform::prefers_reduced_motion();
    let mut frame_index: u32 = 0;

    loop {
        if shape_pulse_generation.load(Ordering::SeqCst) != generation
            || presentation_generation.load(Ordering::SeqCst) != presentation_generation_at_start
        {
            return Ok(());
        }
        if frame_index > 0 && frame_index % 12 == 0 {
            reduced_motion = platform::prefers_reduced_motion();
        }
        frame_index = frame_index.wrapping_add(1);
        let dt = started_at.elapsed().as_secs_f64();
        let cur_w = w_axis.evaluate(start_size.width, pulse_params, dt);
        let cur_h = h_axis.evaluate(start_size.height, pulse_params, dt);
        let settled = reduced_motion
            || dt >= max_secs
            || (frame_index > 2
                && cur_w.is_settled(start_size.width, 0.2, 1.0)
                && cur_h.is_settled(start_size.height, 0.2, 1.0));
        let (position, size) = if settled {
            (start_position, start_size)
        } else {
            let size = LogicalSize::new(cur_w.value.max(80.0), cur_h.value.max(20.0));
            let pos = home_bounds
                .and_then(|home| home.pet_anchor)
                .map(|pet| pet.pulse_position(start_position, start_size, size))
                .unwrap_or_else(|| pulse_target_position(start_position, start_size, size, notch));
            (pos, size)
        };

        let frame_rx = queue_animation_frame(
            window,
            position,
            size,
            scale_factor,
            home_bounds,
            corner_ref,
            vec![
                (Arc::clone(shape_pulse_generation), generation),
                (
                    Arc::clone(presentation_generation),
                    presentation_generation_at_start,
                ),
            ],
        )?;
        if let Ok(result) = frame_rx.recv_timeout(Duration::from_millis(120)) {
            result?;
        }

        if settled {
            break;
        }
        next_frame_at += animation_frame;
        let now = Instant::now();
        if let Some(delay) = next_frame_at.checked_duration_since(now) {
            thread::sleep(delay);
        } else {
            next_frame_at = now;
        }
    }
    Ok(())
}

/// Recheck on the UI thread: queued frames may outlive their animation worker.
pub(crate) fn animation_generations_current(guards: &[(Arc<AtomicU64>, u64)]) -> bool {
    guards
        .iter()
        .all(|(counter, expected)| counter.load(Ordering::SeqCst) == *expected)
}

fn queue_animation_frame(
    window: &tauri::WebviewWindow,
    position: LogicalPosition<f64>,
    size: LogicalSize<f64>,
    scale_factor: f64,
    home: Option<HomeWindowBounds>,
    corner_reference_height: Option<f64>,
    guards: Vec<(Arc<AtomicU64>, u64)>,
) -> tauri::Result<std::sync::mpsc::Receiver<tauri::Result<()>>> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let frame_window = window.clone();
    window.run_on_main_thread(move || {
        let result = if animation_generations_current(&guards) {
            if let Some(home) = home {
                platform::set_island_window_frame_now(
                    &frame_window,
                    position,
                    size,
                    scale_factor,
                    home,
                    corner_reference_height,
                )
            } else {
                frame_window
                    .set_size(size)
                    .and_then(|_| frame_window.set_position(position))
            }
        } else {
            Ok(())
        };
        let _ = tx.send(result);
    })?;
    Ok(rx)
}

/// Displays available to the island selector, in OS enumeration order.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MonitorInfo {
    pub(crate) name: Option<String>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) scale_factor: f64,
    pub(crate) is_primary: bool,
}

#[tauri::command]
pub(crate) fn list_monitors(window: tauri::WebviewWindow) -> Vec<MonitorInfo> {
    let primary = window.primary_monitor().ok().flatten();
    window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|monitor| {
            let is_primary = match &primary {
                Some(primary) => {
                    primary.name() == monitor.name()
                        && primary.position() == monitor.position()
                        && primary.size() == monitor.size()
                }
                None => false,
            };
            MonitorInfo {
                name: monitor.name().cloned(),
                width: monitor.size().width,
                height: monitor.size().height,
                x: monitor.position().x,
                y: monitor.position().y,
                scale_factor: monitor.scale_factor(),
                is_primary,
            }
        })
        .collect()
}

#[tauri::command]
pub(crate) fn get_preferred_monitor(state: State<'_, AppState>) -> Option<String> {
    lock_state(&state.preferred_monitor).clone()
}

/// Persist the display preference; returns the normalized value (empty →
/// None) so the UI mirrors what the backend will actually honor.
#[tauri::command]
pub(crate) fn set_preferred_monitor(
    state: State<'_, AppState>,
    name: Option<String>,
) -> Option<String> {
    let name = name.filter(|name| !name.is_empty());
    *lock_state(&state.preferred_monitor) = name.clone();
    persist_preferred_monitor_name(name.as_deref());
    name
}

pub(crate) fn exit_atoll(app: &AppHandle) {
    let state = app.state::<AppState>();
    let _ = token_history::sync_today_to_history(&state);
    app.cleanup_before_exit();
    std::process::exit(0);
}
pub(crate) fn show_main_window_with_focus(
    app: &AppHandle,
    request_focus: bool,
    open_source: IslandOpenSource,
) {
    if let Some(window) = app.get_webview_window("main") {
        platform::finish_show_for_approval(&window, app, request_focus);
        let _ = app.emit("island-open-requested", open_source);
    }
}
pub(crate) fn show_main_window(app: &AppHandle) {
    show_main_window_with_focus(app, false, IslandOpenSource::Focus);
}
pub(crate) fn show_main_window_for_approval(app: &AppHandle) {
    show_main_window_with_focus(app, true, IslandOpenSource::Focus);
}
/// Surface the island window without expanding it or taking focus — used when
/// a new approval arrives in notify mode and must not interrupt the user.
pub(crate) fn show_island_quietly(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        platform::finish_show_for_approval(&window, app, false);
    }
}
pub(crate) fn approval_notice_is_notify(state: &AppState) -> bool {
    lock_state(&state.approval_notice_mode).as_str() == APPROVAL_NOTICE_NOTIFY
}
pub(crate) fn approval_notice_has_pending(state: &AppState) -> bool {
    state
        .requests
        .lock()
        .map(|requests| {
            requests
                .iter()
                .any(|request| request.status == PermissionStatus::Pending && !request.archived)
        })
        .unwrap_or(false)
}
/// Expand the island onto a pending approval when the user reveals Atoll —
/// clicking its notification, the dock icon, or the island itself — in notify
/// mode. No-op in interrupt mode, which already expands on request arrival.
pub(crate) fn handle_island_reveal_request(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !approval_notice_is_notify(&state) {
        return;
    }
    if !approval_notice_has_pending(&state) {
        return;
    }
    show_main_window(app);
}
/// Post the system notification for a new pending approval (notify mode).
pub(crate) fn send_approval_notification(
    app: &AppHandle,
    agent_label: &str,
    command: &str,
    cwd: &str,
) {
    use tauri_plugin_notification::NotificationExt;
    let language = {
        let state = app.state::<AppState>();
        let value = lock_state(&state.notification_language).clone();
        value
    };
    let (title, body) = approval_notification_copy(agent_label, command, cwd, &language);
    if let Err(error) = app
        .notification()
        .builder()
        .title(title)
        .body(body)
        .sound("default")
        .show()
    {
        eprintln!("[Atoll] approval notification failed: {error}");
    }
}
pub(crate) fn adaptive_hover_poll_interval(
    cursor_over_window: bool,
    distance_pt: Option<f64>,
) -> Duration {
    if cursor_over_window || distance_pt.is_some_and(|distance| distance <= 80.0) {
        Duration::from_millis(16)
    } else {
        Duration::from_millis(80)
    }
}

pub(crate) fn start_island_hover_monitor(app: AppHandle) {
    thread::spawn(move || {
        let mut last_hovering = false;
        let mut last_cursor_over = false;
        let mut last_client: Option<(f64, f64)> = None;
        let mut poll_interval = Duration::from_millis(80);

        loop {
            thread::sleep(poll_interval);

            let Some(window) = app.get_webview_window("main") else {
                continue;
            };

            let cursor_over_window = is_cursor_over_window(&window).unwrap_or(false);
            #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
            let mut hovering = cursor_over_window;

            #[cfg(target_os = "windows")]
            {
                let mut near_window = cursor_over_window;
                if let (Ok(cursor), Ok(pos), Ok(size)) = (
                    window.cursor_position(),
                    window.outer_position(),
                    window.outer_size(),
                ) {
                    let left = pos.x as f64;
                    let top = pos.y as f64;
                    let right = left + size.width as f64;
                    let bottom = top + size.height as f64;
                    let pad = 48.0;
                    near_window = cursor.x >= left - pad
                        && cursor.x <= right + pad
                        && cursor.y >= top - pad
                        && cursor.y <= bottom + pad;

                    if !platform::is_pet_expanded() {
                        let inside = cursor.x >= left
                            && cursor.x <= right
                            && cursor.y >= top
                            && cursor.y <= bottom;
                        let should_ignore = if !inside {
                            true
                        } else if platform::is_left_mouse_button_down() {
                            false
                        } else {
                            let state = app.state::<AppState>();
                            let has_pending = approval_notice_has_pending(&state);
                            let has_reminders =
                                state.windows_pet_has_reminders.load(Ordering::Relaxed);
                            let norm_x = (cursor.x - left) / (size.width as f64).max(1.0);
                            let norm_y = (cursor.y - top) / (size.height as f64).max(1.0);
                            !crate::windows_pet::is_pet_hit(
                                norm_x,
                                norm_y,
                                has_pending,
                                has_reminders,
                            )
                        };
                        platform::update_pet_click_through(&window, should_ignore);
                        if should_ignore {
                            hovering = false;
                        }
                    }
                }
                poll_interval = if near_window {
                    Duration::from_millis(16)
                } else {
                    Duration::from_millis(100)
                };
            }

            #[cfg(target_os = "macos")]
            {
                let distance = if cursor_over_window {
                    Some(0.0)
                } else {
                    platform::cursor_distance_to_island_points(&window)
                };
                poll_interval = adaptive_hover_poll_interval(cursor_over_window, distance);
            }
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            {
                poll_interval = if cursor_over_window {
                    Duration::from_millis(16)
                } else {
                    Duration::from_millis(120)
                };
            }

            let client = if hovering {
                cursor_client_point(&window)
            } else {
                None
            };

            let cursor_over_changed = cursor_over_window != last_cursor_over;
            let hover_changed = hovering != last_hovering;
            let client_changed = hovering && client != last_client;
            if cursor_over_changed || hover_changed || client_changed {
                let _ = app.emit(
                    "island-hover-changed",
                    IslandHoverChanged {
                        hovering,
                        cursor_over_window,
                        client_x: if hovering {
                            client.map(|(x, _)| x)
                        } else {
                            None
                        },
                        client_y: if hovering {
                            client.map(|(_, y)| y)
                        } else {
                            None
                        },
                    },
                );
                last_cursor_over = cursor_over_window;
                last_hovering = hovering;
                last_client = if hovering { client } else { None };
            }
        }
    });
}

/// Work-area changes include taskbar moves, resolution, scaling and unplugging
/// the preferred display. Refresh even while expanded; CSS follows the viewport.
#[cfg(target_os = "windows")]
pub(crate) fn start_windows_pet_display_monitor(app: AppHandle) {
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(1));
        let Some(window) = app.get_webview_window("main") else {
            continue;
        };
        let state = app.state::<AppState>();
        let before = lock_state(&state.home_bounds).and_then(|home| home.pet_anchor);
        if refresh_windows_pet_home(&window, &state).is_err() {
            continue;
        }
        let after = *lock_state(&state.home_bounds);
        let Some(home) = after else {
            continue;
        };
        if home.pet_anchor == before {
            if window.is_visible().unwrap_or(false)
                && !platform::is_context_menu_open()
                && !platform::has_topmost_exstyle(&window)
            {
                let heal_window = window.clone();
                let _ = window.run_on_main_thread(move || {
                    if !platform::is_context_menu_open() {
                        platform::ensure_island_on_top(&heal_window);
                    }
                });
            }
            continue;
        }
        let is_expanded = platform::is_pet_expanded();
        let frame_window = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let (Some(pet), Ok(size)) = (home.pet_anchor, frame_window.outer_size()) {
                let scale = frame_window.scale_factor().unwrap_or(pet.work.scale_factor);
                let size = pet.clamp_size(
                    home.pet_requested_size
                        .unwrap_or_else(|| size.to_logical::<f64>(scale)),
                );
                let mode = if is_expanded {
                    IslandWindowMode::Expanded
                } else {
                    IslandWindowMode::Micro
                };
                let _ = platform::set_island_window_frame_now(
                    &frame_window,
                    pet.position_for_mode(mode, size),
                    size,
                    pet.work.scale_factor,
                    home,
                    None,
                );
            }
        });
    });
}
/// Pick the display the island anchors to: the user's preferred monitor when
/// it is still connected (matched by `Monitor::name()`), otherwise the
/// primary/current display as before.
pub(crate) fn resolve_island_monitor(
    window: &tauri::WebviewWindow,
    preferred_name: Option<&str>,
) -> Option<tauri::window::Monitor> {
    if let Some(preferred) = preferred_name.filter(|name| !name.is_empty()) {
        if let Ok(monitors) = window.available_monitors() {
            if let Some(monitor) = monitors
                .into_iter()
                .find(|monitor| monitor.name().map(String::as_str) == Some(preferred))
            {
                return Some(monitor);
            }
        }
    }
    window
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| window.current_monitor().ok().flatten())
}

pub(crate) fn apply_island_window_mode(
    window: &tauri::WebviewWindow,
    preferred_monitor: Option<&str>,
    mode: IslandWindowMode,
    compact_width: f64,
    compact_left_width: f64,
    expanded_idle: bool,
    expanded_plan: bool,
    panel_height: Option<f64>,
    expanded_wings: (f64, f64),
) -> tauri::Result<Option<HomeWindowBounds>> {
    let monitor = resolve_island_monitor(window, preferred_monitor);
    let Some(monitor) = monitor else {
        return Ok(None);
    };

    platform::apply_island_window_style(window);
    let _ = window.set_background_color(Some(Color(0, 0, 0, 0)));

    let scale_factor = monitor.scale_factor();
    let monitor_position = monitor.position().to_logical::<f64>(scale_factor);
    let monitor_size = monitor.size().to_logical::<f64>(scale_factor);
    let monitor_name = monitor.name();
    let monitor_top = platform::monitor_top_y(window, &monitor);
    let notch = platform::detect_notch_metrics(
        window,
        monitor_name.map(String::as_str),
        monitor_position.x,
        monitor_size.width,
    );

    window.set_size(island_window_logical_size(
        mode,
        compact_width,
        notch,
        expanded_idle,
        expanded_plan,
        panel_height,
        expanded_wings,
    ))?;
    platform::set_island_cursor_events_ignored(window, is_collapsed_pass_through_mode(mode));

    let window_size = island_window_physical_size(
        mode,
        scale_factor,
        compact_width,
        notch,
        expanded_idle,
        expanded_plan,
        panel_height,
        expanded_wings,
    );
    let logical_window_size = window_size.to_logical::<f64>(scale_factor);
    // The compact capsule anchors its left pane against the notch's left
    // edge; the expanded window is screen-centered with symmetric wings.
    let left_pane_width = if compact_left_width > 0.0 {
        compact_left_width
    } else {
        default_compact_left_pane_width(logical_window_size.width, notch)
    };
    let centered_x = compact_window_origin_x(
        monitor_position.x + monitor_size.width / 2.0,
        logical_window_size.width,
        notch,
        left_pane_width,
        mode,
    );
    // Keep the window flush with the physical top edge so the capsule overlaps
    // the notch / menu-bar band; the actual content is pushed below the notch
    // height inside the web view. On non-notched screens this is unchanged.
    let centered_y = monitor_top;
    #[cfg(target_os = "windows")]
    let pet_anchor = {
        let state = window.state::<AppState>();
        let saved_pos = *lock_state(&state.windows_pet_position);
        let pet_size = *lock_state(&state.windows_pet_size);
        let snap_to_edge = *lock_state(&state.windows_pet_snap_to_edge);
        Some(crate::windows_pet::PetAnchor::for_monitor(
            &monitor,
            saved_pos,
            pet_size,
            snap_to_edge,
        ))
    };
    #[cfg(not(target_os = "windows"))]
    let pet_anchor: Option<crate::windows_pet::PetAnchor> = None;
    let pet_requested_size = pet_anchor.map(|_| logical_window_size);
    let logical_window_size = pet_anchor
        .map(|pet| pet.clamp_size(logical_window_size))
        .unwrap_or(logical_window_size);
    let position = pet_anchor
        .map(|pet| pet.position_for_mode(mode, logical_window_size))
        .unwrap_or(LogicalPosition::new(centered_x, centered_y));
    if platform::notch_debug_enabled() {
        eprintln!(
            "[Atoll] island mode {mode:?}: size {}x{} at ({},{}) left_pane={left_pane_width} notch {notch:?}",
            logical_window_size.width,
            logical_window_size.height,
            position.x,
            position.y,
        );
    }
    let home = HomeWindowBounds {
        pet_anchor,
        pet_requested_size,
        position,
        // Fixed reference size for animation scale-factor recovery:
        //   compact_size.width / COMPACT_WINDOW_WIDTH == scale_factor
        // Computed directly so the FALLBACK_NOTCH_WIDTH minimum width floor
        // that island_window_logical_size applies does not distort the ratio.
        compact_size: PhysicalSize::new(
            (COMPACT_WINDOW_WIDTH * scale_factor).round() as u32,
            (collapsed_band_height(&notch) * scale_factor).round() as u32,
        ),
        monitor_top_y: monitor_top,
        monitor_center_x: monitor_position.x + monitor_size.width / 2.0,
        notch,
        screen_geometry: platform::screen_geometry_for_monitor(
            window,
            monitor_name.map(String::as_str),
            monitor_position.x,
            monitor_size.width,
        ),
    };

    #[cfg(target_os = "windows")]
    {
        *lock_state(&window.state::<AppState>().home_bounds) = Some(home);
    }
    platform::set_island_window_frame_now(
        window,
        position,
        logical_window_size,
        scale_factor,
        home,
        Some(logical_window_size.height),
    )?;
    platform::ensure_island_on_top(window);
    Ok(Some(home))
}
pub(crate) fn select_axis_spring_params(
    from_collapsed: bool,
    to_collapsed: bool,
    _expanding: bool,
    duration_override: Option<Duration>,
) -> (crate::spring::SpringParams, crate::spring::SpringParams) {
    use crate::spring::SpringPreset;
    if from_collapsed && !to_collapsed {
        let mut w = SpringPreset::ExpandWidth.params();
        let mut h = SpringPreset::ExpandHeight.params();
        if let Some(d) = duration_override {
            let scale = (d.as_secs_f64() / 0.36).clamp(0.35, 1.5);
            w = w.scaled(scale);
            h = h.scaled(scale);
        }
        (w, h)
    } else if !from_collapsed && to_collapsed {
        let mut w = SpringPreset::CollapseWidth.params();
        let mut h = SpringPreset::CollapseHeight.params();
        if let Some(d) = duration_override {
            if d < Duration::from_millis(240) {
                let scale = (d.as_secs_f64() / 0.28).clamp(0.35, 1.2);
                w = w.scaled(scale);
                h = h.scaled(scale);
            }
        }
        (w, h)
    } else if from_collapsed && to_collapsed {
        let p = SpringPreset::CompactMorph.params();
        (p, p)
    } else {
        let p = SpringPreset::ExpandedResize.params();
        (p, p)
    }
}

pub(crate) fn should_emit_presentation_reveal(
    from_collapsed: bool,
    expanding: bool,
    start_height: f64,
    target_height: f64,
    current_height: f64,
) -> bool {
    from_collapsed
        && expanding
        && target_height > start_height + 1.0
        && (current_height - start_height) / (target_height - start_height) >= 0.60
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn animate_island_window_mode(
    window: &tauri::WebviewWindow,
    mode: IslandWindowMode,
    generation: u64,
    presentation_generation: &Arc<AtomicU64>,
    motion_state: &Arc<Mutex<crate::spring::IslandMotionState>>,
    home_bounds: Option<HomeWindowBounds>,
    notch: NotchMetrics,
    compact_width: f64,
    compact_left_width: f64,
    expanded_wings: (f64, f64),
    expanded_idle: bool,
    expanded_plan: bool,
    panel_height: Option<f64>,
    duration_override: Option<Duration>,
    transition_id: u64,
) -> tauri::Result<()> {
    let _ = window.set_background_color(Some(Color(0, 0, 0, 0)));
    platform::ensure_island_on_top(window);

    #[cfg(target_os = "windows")]
    {
        if let Some(home) = home_bounds {
            if let Some(pet) = home.pet_anchor {
                let raw_target = island_window_logical_size(
                    mode,
                    compact_width,
                    NotchMetrics::default(),
                    expanded_idle,
                    expanded_plan,
                    panel_height,
                    expanded_wings,
                );
                let target_size = pet.clamp_size(raw_target);
                let target_pos = pet.position_for_mode(mode, target_size);
                let reduced = platform::prefers_reduced_motion();
                lock_state(motion_state).reset();

                if matches!(mode, IslandWindowMode::Expanded) {
                    let was_collapsed = !platform::is_pet_expanded();
                    let (ox, oy) = pet.pet_origin_in_panel(target_size);
                    let (tx, rx) = std::sync::mpsc::sync_channel::<tauri::Result<()>>(1);
                    let frame_window = window.clone();
                    let scale = pet.work.scale_factor;
                    let expected_gen = generation;
                    let guard = Arc::clone(presentation_generation);
                    window.run_on_main_thread(move || {
                        let res = if guard.load(Ordering::SeqCst) == expected_gen {
                            platform::clear_island_region(&frame_window);
                            platform::set_island_cursor_events_ignored(&frame_window, false);
                            let frame_res = platform::set_island_window_frame_now(
                                &frame_window,
                                target_pos,
                                target_size,
                                scale,
                                home,
                                None,
                            );
                            platform::ensure_island_on_top(&frame_window);
                            if !was_collapsed || reduced {
                                platform::apply_expanded_round_region(&frame_window);
                            }
                            frame_res
                        } else {
                            Ok(())
                        };
                        let _ = tx.send(res);
                    })?;
                    if let Ok(result) = rx.recv_timeout(Duration::from_secs(2)) {
                        result?;
                    }
                    if presentation_generation.load(Ordering::SeqCst) != generation {
                        return Ok(());
                    }
                    if was_collapsed {
                        let _ = window.emit(
                            "island-presentation-reveal",
                            json!({ "mode": mode, "transitionId": transition_id }),
                        );
                    }
                    let _ = window.emit(
                        "island-presentation-settled",
                        json!({
                            "mode": mode,
                            "transitionId": transition_id,
                            "petOriginX": ox,
                            "petOriginY": oy,
                        }),
                    );
                    if was_collapsed && !reduced {
                        let region_window = window.clone();
                        let region_guard = Arc::clone(presentation_generation);
                        let expected_gen = generation;
                        thread::spawn(move || {
                            thread::sleep(Duration::from_millis(240));
                            if region_guard.load(Ordering::SeqCst) != expected_gen
                                || !platform::is_pet_expanded()
                            {
                                return;
                            }
                            let apply_window = region_window.clone();
                            let _ = region_window.run_on_main_thread(move || {
                                if region_guard.load(Ordering::SeqCst) == expected_gen
                                    && platform::is_pet_expanded()
                                {
                                    platform::apply_expanded_round_region(&apply_window);
                                }
                            });
                        });
                    }
                    return Ok(());
                }

                // Collapsing to Windows desktop pet: keep the HWND stationary while
                // WebView2 plays the GPU CSS shrink animation, then resize once.
                let was_expanded = platform::is_pet_expanded();
                if was_expanded && !reduced {
                    let clear_window = window.clone();
                    let clear_guard = Arc::clone(presentation_generation);
                    let expected_gen = generation;
                    let _ = window.run_on_main_thread(move || {
                        if clear_guard.load(Ordering::SeqCst) == expected_gen {
                            platform::clear_island_region(&clear_window);
                        }
                    });
                    let wait_total = duration_override
                        .map(|d| d.min(Duration::from_millis(180)))
                        .unwrap_or(Duration::from_millis(180));
                    let wait_start = Instant::now();
                    while wait_start.elapsed() < wait_total {
                        if presentation_generation.load(Ordering::SeqCst) != generation {
                            return Ok(());
                        }
                        let remaining = wait_total.saturating_sub(wait_start.elapsed());
                        thread::sleep(remaining.min(Duration::from_millis(16)));
                    }
                }
                if presentation_generation.load(Ordering::SeqCst) != generation {
                    return Ok(());
                }
                let (tx, rx) = std::sync::mpsc::sync_channel::<tauri::Result<()>>(1);
                let frame_window = window.clone();
                let scale = pet.work.scale_factor;
                let expected_gen = generation;
                let guard = Arc::clone(presentation_generation);
                window.run_on_main_thread(move || {
                    let res = if guard.load(Ordering::SeqCst) == expected_gen {
                        platform::set_island_cursor_events_ignored(&frame_window, true);
                        let frame_res = platform::set_island_window_frame_now(
                            &frame_window,
                            target_pos,
                            target_size,
                            scale,
                            home,
                            None,
                        );
                        platform::ensure_island_on_top(&frame_window);
                        frame_res
                    } else {
                        Ok(())
                    };
                    let _ = tx.send(res);
                })?;
                if let Ok(result) = rx.recv_timeout(Duration::from_secs(2)) {
                    result?;
                }
                if presentation_generation.load(Ordering::SeqCst) != generation {
                    return Ok(());
                }
                let _ = window.emit(
                    "island-presentation-settled",
                    json!({ "mode": mode, "transitionId": transition_id }),
                );
                return Ok(());
            }
        }
    }

    if matches!(mode, IslandWindowMode::Expanded) {
        platform::set_island_cursor_events_ignored(window, false);
    } else {
        #[cfg(target_os = "windows")]
        platform::set_island_cursor_events_ignored(window, true);
    }

    let scale_factor = home_bounds
        .map(|home| home.compact_size.width as f64 / COMPACT_WINDOW_WIDTH)
        .unwrap_or_else(|| window.scale_factor().unwrap_or(1.0));
    let start_position = window.outer_position()?.to_logical::<f64>(scale_factor);
    let start_size = window.outer_size()?;
    let start_logical_size = start_size.to_logical::<f64>(scale_factor);
    // Live notch metrics from AppState (kept current by the snap path and the
    // display-change monitor). Falling back to NotchMetrics::default() here
    // would silently size an expanded window without the extra_top camera-
    // housing band, clipping its content.
    let notch = if notch.has_notch {
        notch
    } else {
        home_bounds.map(|home| home.notch).unwrap_or_default()
    };
    let target_size = island_window_physical_size(
        mode,
        scale_factor,
        compact_width,
        notch,
        expanded_idle,
        expanded_plan,
        panel_height,
        expanded_wings,
    );
    let target_logical_size = target_size.to_logical::<f64>(scale_factor);
    let target_logical_size = home_bounds
        .and_then(|home| home.pet_anchor)
        .map(|pet| pet.clamp_size(target_logical_size))
        .unwrap_or(target_logical_size);
    // Center the target window on the screen center.  Using monitor_center_x
    // instead of deriving from home.position avoids mis-centering when the
    // initial home position was set from a narrower mode (e.g. dormant 260px
    // vs compact 460px).
    let (target_x, target_y) = home_bounds
        .map(|home| {
            if let Some(pet) = home.pet_anchor {
                let position = pet.position_for_mode(mode, target_logical_size);
                return (position.x, position.y);
            }
            // The compact capsule anchors its left pane against the notch's
            // left edge; the expanded window is screen-centered with
            // symmetric wings (no drift during the resize animation).
            let left_pane_width = if compact_left_width > 0.0 {
                compact_left_width
            } else {
                default_compact_left_pane_width(target_logical_size.width, home.notch)
            };
            (
                compact_window_origin_x(
                    home.monitor_center_x,
                    target_logical_size.width,
                    home.notch,
                    left_pane_width,
                    mode,
                ),
                home.position.y,
            )
        })
        .unwrap_or_else(|| {
            (
                start_position.x
                    + (start_size.width as f64 / scale_factor - target_logical_size.width) / 2.0,
                start_position.y,
            )
        });
    // Frame pacing from the live display: ProMotion panels animate at 120 Hz
    // instead of the 60 Hz default, halving per-frame visual stepping.
    let animation_frame = platform::display_animation_frame_interval(window);
    let collapsed_height = home_bounds
        .and_then(|home| home.pet_anchor.map(|pet| pet.pet_size))
        .unwrap_or_else(|| collapsed_band_height(&notch));
    // Overshoot only when growing out of the menu-bar pill. Resizing between
    // already-expanded sizes (idle → settings/tokens) stays cubic so AppKit
    // never has to grow past the target and shrink back — that path felt
    // stuttery under heavy WebView content.
    let from_collapsed = start_logical_size.height <= collapsed_height + 1.0;
    let to_collapsed = is_collapsed_pass_through_mode(mode);
    let expanding = target_logical_size.width > start_logical_size.width
        || target_logical_size.height > start_logical_size.height;
    let (w_params, h_params) =
        select_axis_spring_params(from_collapsed, to_collapsed, expanding, duration_override);
    let corner_ref = Some(animation_corner_reference_height(
        start_logical_size.height,
        target_logical_size.height,
        collapsed_height,
    ));
    let started_at = Instant::now();
    let (vx0, vy0, vw0, vh0) = lock_state(motion_state).inherited_velocities(started_at);
    let start_x_axis = crate::spring::SpringAxis {
        value: start_position.x,
        velocity: vx0,
    };
    let start_y_axis = crate::spring::SpringAxis {
        value: start_position.y,
        velocity: vy0,
    };
    let start_w_axis = crate::spring::SpringAxis {
        value: start_logical_size.width,
        velocity: vw0,
    };
    let start_h_axis = crate::spring::SpringAxis {
        value: start_logical_size.height,
        velocity: vh0,
    };
    let max_secs = match duration_override {
        Some(d) => d.as_secs_f64().max(0.55).min(2.0),
        None => (w_params.response.max(h_params.response) * 2.6).clamp(0.45, 1.4),
    };
    let mut reveal_emitted = false;
    let mut next_frame_at = started_at;
    let mut reduced_motion = platform::prefers_reduced_motion();
    let mut frame_index: u32 = 0;

    loop {
        if presentation_generation.load(Ordering::SeqCst) != generation {
            return Ok(());
        }
        if frame_index > 0 && frame_index % 12 == 0 {
            reduced_motion = platform::prefers_reduced_motion();
        }
        frame_index = frame_index.wrapping_add(1);

        let dt = started_at.elapsed().as_secs_f64();
        let cur_w = start_w_axis.evaluate(target_logical_size.width, w_params, dt);
        let cur_h = start_h_axis.evaluate(target_logical_size.height, h_params, dt);
        let cur_x = start_x_axis.evaluate(target_x, w_params, dt);
        let cur_y = start_y_axis.evaluate(target_y, h_params, dt);

        let settled = reduced_motion
            || dt >= max_secs
            || (cur_w.is_settled(target_logical_size.width, 0.25, 1.5)
                && cur_h.is_settled(target_logical_size.height, 0.25, 1.5)
                && cur_x.is_settled(target_x, 0.25, 1.5)
                && cur_y.is_settled(target_y, 0.25, 1.5));

        let (position, size) = if settled {
            lock_state(motion_state).reset();
            (
                LogicalPosition::new(target_x, target_y),
                target_logical_size,
            )
        } else {
            let size = LogicalSize::new(cur_w.value.max(72.0), cur_h.value.max(20.0));
            let pos = home_bounds
                .and_then(|home| home.pet_anchor)
                .map(|pet| {
                    let clamped = pet.clamp_size(size);
                    let max_x = pet.work.left + (pet.work.width - clamped.width).max(0.0);
                    let max_y = pet.work.top + (pet.work.height - clamped.height).max(0.0);
                    LogicalPosition::new(
                        cur_x.value.clamp(pet.work.left, max_x),
                        cur_y.value.clamp(pet.work.top, max_y),
                    )
                })
                .unwrap_or_else(|| LogicalPosition::new(cur_x.value, cur_y.value));
            *lock_state(motion_state) = crate::spring::IslandMotionState {
                x: crate::spring::SpringAxis {
                    value: pos.x,
                    velocity: cur_x.velocity,
                },
                y: crate::spring::SpringAxis {
                    value: pos.y,
                    velocity: cur_y.velocity,
                },
                width: crate::spring::SpringAxis {
                    value: size.width,
                    velocity: cur_w.velocity,
                },
                height: crate::spring::SpringAxis {
                    value: size.height,
                    velocity: cur_h.velocity,
                },
                updated_at: Some(Instant::now()),
            };
            (pos, size)
        };

        if !reveal_emitted
            && (settled
                || should_emit_presentation_reveal(
                    from_collapsed,
                    expanding,
                    start_logical_size.height,
                    target_logical_size.height,
                    size.height,
                ))
        {
            if from_collapsed && expanding && !to_collapsed {
                reveal_emitted = true;
                let _ = window.emit(
                    "island-presentation-reveal",
                    json!({ "mode": mode, "transitionId": transition_id }),
                );
            }
        }

        let frame_rx = queue_animation_frame(
            window,
            position,
            size,
            scale_factor,
            home_bounds,
            corner_ref,
            vec![(Arc::clone(presentation_generation), generation)],
        )?;
        loop {
            if presentation_generation.load(Ordering::SeqCst) != generation {
                return Ok(());
            }
            if let Ok(result) = frame_rx.recv_timeout(Duration::from_millis(120)) {
                result?;
                break;
            }
            if started_at.elapsed().as_secs_f64() >= max_secs {
                break;
            }
        }

        if settled {
            // #region agent log
            #[cfg(target_os = "windows")]
            if matches!(mode, IslandWindowMode::Expanded) {
                crate::diagnostics::debug_log(
                    "H-B",
                    "lib.rs:animate_island_window_mode",
                    "expand animation finished",
                    serde_json::json!({
                        "mode": format!("{:?}", mode),
                        "targetW": target_size.width,
                        "targetH": target_size.height,
                        "alwaysOnTopAtEnd": window.is_always_on_top().unwrap_or(false),
                    }),
                );
            }
            // #endregion
            platform::ensure_island_on_top(window);
            break;
        }

        next_frame_at += animation_frame;
        let now = Instant::now();
        if let Some(delay) = next_frame_at.checked_duration_since(now) {
            thread::sleep(delay);
        } else {
            next_frame_at = now;
        }
    }

    let (sync_tx, sync_rx) = std::sync::mpsc::sync_channel::<()>(1);
    let _ = window.run_on_main_thread(move || {
        let _ = sync_tx.send(());
    });
    let _ = sync_rx.recv_timeout(Duration::from_secs(2));

    // The animation loop aborts without an epilogue once superseded, but a
    // newer presentation can still start while we were waiting for the main
    // thread above. Guard the cursor-event toggle and the settled emit: a
    // stale collapse re-enabling click pass-through over a fresh expand is
    // what leaves an expanded island that ignores every pointer event.
    if presentation_generation.load(Ordering::SeqCst) != generation {
        return Ok(());
    }
    platform::refresh_island_window_shadow(window, matches!(mode, IslandWindowMode::Expanded));
    platform::set_island_cursor_events_ignored_if_current(
        window,
        is_collapsed_pass_through_mode(mode),
        Arc::clone(presentation_generation),
        generation,
    );
    let _ = window.emit(
        "island-presentation-settled",
        json!({ "mode": mode, "transitionId": transition_id }),
    );
    Ok(())
}
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn interpolate_f64(start: f64, end: f64, progress: f64) -> f64 {
    start + (end - start) * progress
}

/// Reference height used to map current animated height onto `[collapsed_radius, 22pt]`.
/// When transitioning between collapsed and any expanded height (idle 240, default 320,
/// plan/settings 680), using `max(start_h, target_h)` guarantees the corner smoothly
/// sweeps the full range and lands at exact 22pt/collapsed_radius; when resizing
/// between two already-expanded heights, `min(start_h, target_h)` locks corners at 22pt.
pub(crate) fn animation_corner_reference_height(
    start_height: f64,
    target_height: f64,
    collapsed_height: f64,
) -> f64 {
    let start_expanded = start_height > collapsed_height + 1.0;
    let target_expanded = target_height > collapsed_height + 1.0;
    if start_expanded && target_expanded {
        start_height.min(target_height)
    } else {
        start_height.max(target_height)
    }
}

pub(crate) fn island_corner_radius(
    current_height: f64,
    collapsed_height: f64,
    reference_expanded_height: f64,
    collapsed_radius: f64,
) -> f64 {
    let span = (reference_expanded_height - collapsed_height).max(1.0);
    let progress = ((current_height - collapsed_height) / span).clamp(0.0, 1.0);
    collapsed_radius + (EXPANDED_WINDOW_CORNER_RADIUS - collapsed_radius) * progress
}
pub(crate) fn expanded_window_width(expanded_plan: bool, expanded_settings: bool) -> f64 {
    if expanded_plan {
        EXPANDED_PLAN_WINDOW_WIDTH
    } else if expanded_settings {
        EXPANDED_SETTINGS_WINDOW_WIDTH
    } else {
        EXPANDED_WINDOW_WIDTH
    }
}
pub(crate) fn expanded_window_height(
    expanded_idle: bool,
    expanded_plan: bool,
    panel_height: Option<f64>,
) -> f64 {
    if expanded_plan {
        EXPANDED_PLAN_WINDOW_HEIGHT
    } else if let Some(height) = panel_height {
        height
    } else if expanded_idle {
        EXPANDED_IDLE_WINDOW_HEIGHT
    } else {
        EXPANDED_WINDOW_HEIGHT
    }
}
pub(crate) fn island_window_logical_size(
    mode: IslandWindowMode,
    compact_width: f64,
    notch: NotchMetrics,
    expanded_idle: bool,
    expanded_plan: bool,
    panel_height: Option<f64>,
    expanded_wings: (f64, f64),
) -> LogicalSize<f64> {
    let compact_width = sanitize_compact_width(compact_width);
    let min_notch_width = if notch.has_notch { notch.width } else { 0.0 };
    match mode {
        // Windows-only transparent desktop pet canvas; fixed square size so
        // floating badges never resize or jitter the mascot.
        IslandWindowMode::Micro => {
            let side = sanitize_micro_width(compact_width);
            LogicalSize::new(side, side)
        }
        // Dormant sits within the menu-bar band. On notched displays the pill
        // spans the notch plus padding on each side; logo is left-aligned inside
        // the pill so it stays in the left wing, not under the camera housing.
        IslandWindowMode::Dormant => {
            let reference_notch = if notch.has_notch {
                notch.width
            } else {
                FALLBACK_NOTCH_WIDTH
            };
            let w = reference_notch + 2.0 * DORMANT_NOTCH_PADDING;
            LogicalSize::new(w, collapsed_band_height(&notch))
        }
        IslandWindowMode::Compact => {
            // Compact sits in the menu-bar band (same as dormant) — no extra_top.
            // On notched displays the capsule must be at least as wide as the
            // camera housing so it visually fuses with it (Dynamic-Island style),
            // and exactly as tall so its bottom edge is flush with the notch.
            let w = if notch.has_notch {
                compact_width.max(notch.width)
            } else {
                compact_width
            };
            LogicalSize::new(w, collapsed_band_height(&notch))
        }
        IslandWindowMode::Expanded => {
            // On notched displays the header row stays beside the housing with
            // SYMMETRIC wings: each wing = max(measured left need, measured
            // right need), the window is screen-centered, so the notch column
            // always sits exactly on the housing and the resize animation is
            // drift-free (both edges grow outward evenly). Wider panel
            // variants (plan/settings 680) still win when larger.
            let base = expanded_window_width(expanded_plan, panel_height.is_some());
            let w = if notch.has_notch {
                let left_wing = if expanded_wings.0 > 0.0 {
                    expanded_wings.0
                } else {
                    EXPANDED_WING_FALLBACK_WIDTH
                };
                let right_wing = if expanded_wings.1 > 0.0 {
                    expanded_wings.1
                } else {
                    EXPANDED_WING_FALLBACK_WIDTH
                };
                let wing = left_wing.max(right_wing);
                base.max(min_notch_width + 2.0 * wing)
            } else {
                base
            };
            // extra_top covers the camera-housing band; the header shares it
            // with the notch (three-column wing layout in panel.css), so the
            // panel body starts below the band with the full expanded height.
            let extra_top = if notch.has_notch {
                notch.height + NOTCH_COVER_PADDING
            } else {
                0.0
            };
            LogicalSize::new(
                w,
                expanded_window_height(expanded_idle, expanded_plan, panel_height) + extra_top,
            )
        }
    }
}
pub(crate) fn island_window_physical_size(
    mode: IslandWindowMode,
    scale_factor: f64,
    compact_width: f64,
    notch: NotchMetrics,
    expanded_idle: bool,
    expanded_plan: bool,
    panel_height: Option<f64>,
    expanded_wings: (f64, f64),
) -> PhysicalSize<u32> {
    let logical_size = island_window_logical_size(
        mode,
        compact_width,
        notch,
        expanded_idle,
        expanded_plan,
        panel_height,
        expanded_wings,
    );

    PhysicalSize::new(
        (logical_size.width * scale_factor).round() as u32,
        (logical_size.height * scale_factor).round() as u32,
    )
}
pub(crate) fn sanitize_compact_width(width: f64) -> f64 {
    if !width.is_finite() {
        return COMPACT_WINDOW_WIDTH;
    }
    width.clamp(MIN_COMPACT_WINDOW_WIDTH, EXPANDED_WINDOW_WIDTH)
}
pub(crate) fn sanitize_micro_width(width: f64) -> f64 {
    crate::windows_pet::sanitize_pet_size(width)
}
pub(crate) fn should_persist_compact_width(mode: IslandWindowMode) -> bool {
    !matches!(mode, IslandWindowMode::Micro)
}
pub(crate) fn resolve_presentation_width(
    mode: IslandWindowMode,
    width_param: Option<f64>,
    saved_compact_width: f64,
) -> f64 {
    if matches!(mode, IslandWindowMode::Micro) {
        return width_param
            .map(sanitize_micro_width)
            .unwrap_or(MICRO_WINDOW_WIDTH);
    }
    width_param
        .map(sanitize_compact_width)
        .unwrap_or(saved_compact_width)
}

/// Why the island window was opened. A global-hotkey summon toggles in the
/// frontend (press again to collapse, no idle auto-collapse); every other
/// opener keeps the expand-then-idle-collapse behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum IslandOpenSource {
    Summon,
    Focus,
}

/// Compose the system-notification copy for a new approval request.
pub(crate) fn approval_notification_copy(
    agent_label: &str,
    command: &str,
    cwd: &str,
    language: &str,
) -> (String, String) {
    let first_line = command.lines().next().unwrap_or("").trim();
    let mut summary: String = first_line.chars().take(140).collect();
    if first_line.chars().count() > 140 {
        summary.push('…');
    }
    let project = cwd
        .rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or(cwd);
    if language == "zh-CN" {
        (
            format!("{agent_label} 请求批准"),
            format!("{summary}\n{project} · 点击通知打开 Atoll"),
        )
    } else {
        (
            format!("{agent_label} requests approval"),
            format!("{summary}\n{project} · Click to open Atoll"),
        )
    }
}

/// Cursor position within the island, in logical points. macOS reads both
/// sides natively in AppKit points; tao's getters disagree across displays
/// with different scale factors (see platform::global_cursor_point).
#[cfg(target_os = "macos")]
pub(crate) fn cursor_client_point(window: &tauri::WebviewWindow) -> Option<(f64, f64)> {
    let (min_x, _min_y, _max_x, max_y) = platform::island_window_frame_points(window)?;
    let (cursor_x, cursor_y) = platform::global_cursor_point()?;
    Some((cursor_x - min_x, max_y - cursor_y))
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn cursor_client_point(window: &tauri::WebviewWindow) -> Option<(f64, f64)> {
    let scale = window.scale_factor().ok()?;
    let cursor = window.cursor_position().ok()?.to_logical::<f64>(scale);
    let origin = window.outer_position().ok()?.to_logical::<f64>(scale);
    Some((cursor.x - origin.x, cursor.y - origin.y))
}

/// Hover hit-test in one consistent coordinate space. tao's `cursor_position`
/// rescales global points by the PRIMARY display's scale factor while
/// `outer_position`/`outer_size` use the window's own scale factor, so on a
/// mixed-DPI multi-display setup (e.g. 2x Retina + 1x external) the rect and
/// the cursor land in different spaces and hover never matches once the
/// island sits on the lower-scale display. macOS therefore compares
/// NSEvent mouseLocation against NSWindow frame directly; Windows reports
/// physical pixels on both sides and keeps the tao path.
#[cfg(target_os = "macos")]
pub(crate) fn is_cursor_over_window(window: &tauri::WebviewWindow) -> tauri::Result<bool> {
    if !window.is_visible()? {
        return Ok(false);
    }

    let Some((min_x, min_y, max_x, max_y)) = platform::island_window_frame_points(window) else {
        return Ok(false);
    };
    let (cursor_x, cursor_y) = platform::global_cursor_point().unwrap_or((f64::NAN, f64::NAN));
    let padding = 8.0;

    Ok(cursor_x >= min_x - padding
        && cursor_x <= max_x + padding
        && cursor_y >= min_y - padding
        && cursor_y <= max_y + padding)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn is_cursor_over_window(window: &tauri::WebviewWindow) -> tauri::Result<bool> {
    if !window.is_visible()? {
        return Ok(false);
    }

    let cursor = window.cursor_position()?;
    let position = window.outer_position()?;
    let size = window.outer_size()?;
    let padding = 8.0;

    let left = position.x as f64 - padding;
    let top = position.y as f64 - padding;
    let right = position.x as f64 + size.width as f64 + padding;
    let bottom = position.y as f64 + size.height as f64 + padding;

    Ok(cursor.x >= left && cursor.x <= right && cursor.y >= top && cursor.y <= bottom)
}

pub(crate) fn default_compact_left_pane_width(compact_width: f64, notch: NotchMetrics) -> f64 {
    if notch.has_notch {
        ((compact_width - notch.width).max(0.0) / 2.0).max(28.0)
    } else {
        (compact_width / 2.0).max(28.0)
    }
}

pub(crate) fn compact_window_origin_x(
    monitor_center_x: f64,
    window_width: f64,
    notch: NotchMetrics,
    left_pane_width: f64,
    mode: IslandWindowMode,
) -> f64 {
    // The compact capsule anchors its left pane against the notch's left
    // edge; the expanded window is screen-centered with symmetric wings, so
    // its resize animation never drifts; dormant/micro stay centered too.
    if notch.has_notch && matches!(mode, IslandWindowMode::Compact) {
        monitor_center_x - notch.width / 2.0 - left_pane_width.max(0.0)
    } else {
        monitor_center_x - window_width / 2.0
    }
}

pub(crate) fn is_collapsed_pass_through_mode(mode: IslandWindowMode) -> bool {
    matches!(
        mode,
        IslandWindowMode::Micro | IslandWindowMode::Compact | IslandWindowMode::Dormant
    )
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn ease_out_cubic(progress: f64) -> f64 {
    1.0 - (1.0 - progress).powi(3)
}

/// Under-damped spring step response, normalized so it settles exactly at 1.0.
/// Launches with an initial velocity (fast start like the old ease-out-back),
/// decelerates, overshoots ~2%, peaks around 70–80% of the duration, then
/// settles without dipping — the Dynamic-Island expand feel.
/// ζ = 0.72, ω = 5.5, v₀ = 2.2.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn ease_out_spring(progress: f64) -> f64 {
    let zeta: f64 = 0.72;
    let omega: f64 = 5.5;
    let v0: f64 = 2.2;
    let omega_d = omega * (1.0 - zeta * zeta).sqrt();
    let c = (zeta * omega - v0) / omega_d;
    let value = |t: f64| {
        let decay = (-zeta * omega * t).exp();
        1.0 - decay * ((omega_d * t).cos() + c * (omega_d * t).sin())
    };
    let end = value(1.0);
    if end.abs() < 1e-9 {
        return progress.clamp(0.0, 1.0);
    }
    value(progress.clamp(0.0, 1.0)) / end
}
