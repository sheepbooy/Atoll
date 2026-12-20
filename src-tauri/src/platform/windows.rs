use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
fn hidden_command(program: &str) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Monitor, WebviewWindow};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, BOOL, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, GetMonitorInfoW,
    MonitorFromWindow, SetWindowRgn, MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST, RGN_OR,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow, SetWindowPos,
    SystemParametersInfoW, HWND_TOPMOST, SPI_GETCLIENTAREAANIMATION, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_SHOWWINDOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use super::SessionHost;
use crate::{AppState, HomeWindowBounds};

struct InstanceMutex(#[allow(dead_code)] HANDLE);

unsafe impl Send for InstanceMutex {}
unsafe impl Sync for InstanceMutex {}

static SINGLE_INSTANCE_MUTEX: OnceLock<InstanceMutex> = OnceLock::new();

/// Chooses the native hit-test silhouette: rounded panel or right-edge pill.
static IS_EXPANDED: AtomicBool = AtomicBool::new(false);

/// Returns false when another Atoll instance already holds the global mutex.
pub fn ensure_single_instance() -> bool {
    let name: Vec<u16> = "Global\\com.atoll.agentisland\0".encode_utf16().collect();

    unsafe {
        let handle = match CreateMutexW(None, true, PCWSTR(name.as_ptr())) {
            Ok(handle) => handle,
            Err(error) => {
                eprintln!("Atoll single-instance mutex failed: {error}");
                return true;
            }
        };

        if GetLastError() == ERROR_ALREADY_EXISTS {
            eprintln!("Atoll is already running.");
            return false;
        }

        let _ = SINGLE_INSTANCE_MUTEX.set(InstanceMutex(handle));
    }

    true
}

pub fn apply_island_window_style(window: &WebviewWindow) {
    let _ = window.set_always_on_top(true);
    let _ = window.set_min_size(Some(LogicalSize::new(
        crate::MICRO_WINDOW_WIDTH,
        crate::MICRO_WINDOW_HEIGHT,
    )));
    // The HWND region clips transparent corners; the visible pill is clickable.
    let _ = window.set_ignore_cursor_events(false);
}

/// Re-assert topmost on Windows without moving or resizing the window. Full-screen
/// and other topmost apps (Codex Desktop, Cursor, etc.) can demote the island even
/// while `is_always_on_top()` still reads true, which makes it look like it vanished.
pub fn ensure_island_on_top(window: &WebviewWindow) {
    set_island_topmost(window, false);
}

/// Show and re-assert the island as topmost in the same native operation.
///
/// Tauri's `show()` + `set_always_on_top(true)` can leave the HWND hidden or
/// visually demoted after a Windows updater relaunch. `SWP_SHOWWINDOW` makes
/// the display transition explicit while `SWP_NOACTIVATE` preserves Atoll's
/// background behavior for tray/startup show paths.
pub fn show_island_on_top(window: &WebviewWindow) {
    let _ = window.show();
    set_island_topmost(window, true);
}

fn set_island_topmost(window: &WebviewWindow, show: bool) {
    if let Some(hwnd) = window_hwnd(window) {
        let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        if show {
            flags |= SWP_SHOWWINDOW;
        }
        unsafe {
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
        }
        return;
    }
    let _ = window.set_always_on_top(true);
    if show {
        let _ = window.show();
    }
}

/// Keep the visible surface interactive in both presentations. A native region
/// excludes transparent corners rather than making the entire pill click-through.
pub fn set_island_cursor_events_ignored(window: &WebviewWindow, ignore: bool) {
    IS_EXPANDED.store(!ignore, Ordering::Release);
    let _ = window.set_ignore_cursor_events(false);
    if let (Ok(size), Ok(scale)) = (window.outer_size(), window.scale_factor()) {
        apply_island_region(window, size.width as i32, size.height as i32, scale);
    }
}

fn set_force_interactive(window: &WebviewWindow, _force: bool) {
    let _ = window.set_ignore_cursor_events(false);
}

fn apply_island_region(window: &WebviewWindow, width: i32, height: i32, scale: f64) {
    let Some(hwnd) = window_hwnd(window) else {
        return;
    };
    let expanded = IS_EXPANDED.load(Ordering::Acquire);
    let radius = ((if expanded { 22.0 } else { 16.0 }) * scale).round() as i32;
    unsafe {
        let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
        if region.0.is_null() {
            return;
        }
        if !expanded {
            let right = CreateRectRgn(width / 2, 0, width + 1, height + 1);
            if !right.0.is_null() {
                let _ = CombineRgn(region, region, right, RGN_OR);
                let _ = DeleteObject(right);
            }
        }
        // SetWindowRgn transfers ownership on success.
        if SetWindowRgn(hwnd, region, true) == 0 {
            let _ = DeleteObject(region);
        }
    }
}

pub fn monitor_work_area_top(window: &WebviewWindow, monitor: &Monitor) -> f64 {
    if let Some(top) = work_area_top_from_hwnd(window) {
        return top;
    }

    let scale_factor = monitor.scale_factor();
    monitor.position().to_logical::<f64>(scale_factor).y
}

pub fn set_island_window_frame_now(
    window: &WebviewWindow,
    position: LogicalPosition<f64>,
    size: LogicalSize<f64>,
    scale_factor: f64,
    home: HomeWindowBounds,
    _corner_reference_height: Option<f64>,
) -> tauri::Result<()> {
    // Read live geometry: a display change may occur during an animation.
    let live_edge = crate::lock_state(&window.state::<AppState>().home_bounds)
        .and_then(|home| home.edge_anchor)
        .or(home.edge_anchor);
    let (position, size, scale) = if let Some(edge) = live_edge {
        let size = edge.size(size);
        let anchored = edge.position(size);
        let y = if Some(edge) != home.edge_anchor {
            anchored.y
        } else {
            position
                .y
                .clamp(edge.top, edge.top + edge.height - size.height)
        };
        (LogicalPosition::new(anchored.x, y), size, edge.scale_factor)
    } else {
        (position, size, scale_factor)
    };
    let (position, size) = if let Some(edge) = live_edge {
        // Round the size first and subtract it from the physical right edge.
        // Rounding logical x and width independently can drift one pixel at
        // fractional DPI scales during the resize spring.
        edge.physical_frame(position.y, size)
    } else {
        (
            position.to_physical::<i32>(scale),
            size.to_physical::<u32>(scale),
        )
    };
    if let Some(hwnd) = window_hwnd(window) {
        unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                position.x,
                position.y,
                size.width as i32,
                size.height as i32,
                SWP_NOACTIVATE,
            )
            .map_err(|error| tauri::Error::Anyhow(error.into()))?;
        }
    } else {
        window.set_size(size)?;
        window.set_position(position)?;
    }
    apply_island_region(window, size.width as i32, size.height as i32, scale);
    Ok(())
}

pub fn refresh_island_window_shadow(_window: &WebviewWindow, _expanded: bool) {}

pub fn set_island_window_frame(
    window: &WebviewWindow,
    position: LogicalPosition<f64>,
    size: LogicalSize<f64>,
    scale_factor: f64,
    home: Option<HomeWindowBounds>,
) -> tauri::Result<()> {
    let Some(home) = home else {
        window.set_size(size)?;
        return window.set_position(position);
    };
    set_island_window_frame_now(window, position, size, scale_factor, home, None)
}

/// True when the user disabled window animations (client-area animation
/// off in "System > Accessibility > Visual effects"), which Windows treats
/// as the reduce-motion signal.
pub fn prefers_reduced_motion() -> bool {
    unsafe {
        let mut enabled: BOOL = BOOL(1);
        let ok = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut enabled as *mut _ as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        ok.is_ok() && !enabled.as_bool()
    }
}

pub fn remember_foreground_window(app: &AppHandle) {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return;
    }

    if let Ok(mut guard) = app.state::<AppState>().previous_app_pid.lock() {
        *guard = Some(hwnd.0 as i64);
    }
}

pub fn try_restore_foreground_window(state: &AppState) -> bool {
    let previous = state
        .previous_app_pid
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());

    let Some(raw) = previous else {
        return false;
    };

    let hwnd = windows::Win32::Foundation::HWND(raw as *mut _);
    if hwnd.0.is_null() {
        return false;
    }

    unsafe { SetForegroundWindow(hwnd).as_bool() }
}

pub fn detect_claude_session_host(cwd: &str) -> SessionHost {
    let _ = cwd;
    if foreground_process_name()
        .map(|name| name.eq_ignore_ascii_case("Claude.exe"))
        .unwrap_or(false)
    {
        return SessionHost::ClaudeDesktop;
    }
    if foreground_is_terminal_process() {
        return SessionHost::ClaudeCli;
    }
    if claude_desktop_window_exists() {
        return SessionHost::ClaudeDesktop;
    }
    SessionHost::Unknown
}

pub fn detect_codex_session_host(cwd: &str) -> SessionHost {
    let _ = cwd;
    if foreground_process_name()
        .map(|name| name.eq_ignore_ascii_case("Codex.exe"))
        .unwrap_or(false)
    {
        return SessionHost::CodexDesktop;
    }
    if foreground_is_terminal_process() {
        return SessionHost::CodexCli;
    }
    if codex_desktop_window_exists() {
        return SessionHost::CodexDesktop;
    }
    SessionHost::Unknown
}

pub fn detect_claude_session_host_from_peer_pid(pid: u32) -> SessionHost {
    let _ = pid;
    if foreground_is_terminal_process() {
        return SessionHost::ClaudeCli;
    }
    if claude_desktop_window_exists() {
        return SessionHost::ClaudeDesktop;
    }
    SessionHost::Unknown
}

pub fn detect_codex_session_host_from_peer_pid(pid: u32) -> SessionHost {
    let _ = pid;
    if foreground_is_terminal_process() {
        return SessionHost::CodexCli;
    }
    if codex_desktop_window_exists() {
        return SessionHost::CodexDesktop;
    }
    SessionHost::Unknown
}

pub fn is_claude_desktop_app_running() -> bool {
    claude_desktop_window_exists()
}

pub fn is_codex_desktop_app_running() -> bool {
    codex_desktop_window_exists()
}

pub fn detect_zcode_session_host(cwd: &str) -> SessionHost {
    let _ = cwd;
    if foreground_process_name()
        .map(|name| name.eq_ignore_ascii_case("ZCode.exe"))
        .unwrap_or(false)
    {
        return SessionHost::ZcodeDesktop;
    }
    if foreground_is_terminal_process() {
        return SessionHost::ZcodeCli;
    }
    if zcode_desktop_window_exists() {
        return SessionHost::ZcodeDesktop;
    }
    SessionHost::Unknown
}

pub fn is_zcode_desktop_app_running() -> bool {
    zcode_desktop_window_exists()
}

fn foreground_process_name() -> Option<String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        process_name_for_hwnd(hwnd)
    }
}

fn foreground_is_terminal_process() -> bool {
    foreground_process_name()
        .map(|name| is_terminal_process_name(&name))
        .unwrap_or(false)
}

fn is_terminal_hwnd(hwnd: windows::Win32::Foundation::HWND) -> bool {
    process_name_for_hwnd(hwnd)
        .map(|name| is_terminal_process_name(&name))
        .unwrap_or(false)
}

fn is_terminal_process_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "windowsterminal.exe" | "wt.exe" | "cmd.exe" | "powershell.exe" | "pwsh.exe"
    )
}

fn process_name_for_hwnd(hwnd: windows::Win32::Foundation::HWND) -> Option<String> {
    use windows::Win32::System::ProcessStatus::K32GetProcessImageFileNameW;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 260];
        let len = K32GetProcessImageFileNameW(process, &mut buffer);
        if len == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buffer[..len as usize]);
        Some(path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string())
    }
}

pub fn focus_claude_app() -> Result<(), String> {
    if try_focus_claude_process() {
        return Ok(());
    }

    hidden_command("cmd")
        .args(["/C", "start", "", "Claude"])
        .spawn()
        .map_err(|error| format!("Failed to focus Claude: {error}"))?;
    Ok(())
}

pub fn focus_codex_app() -> Result<(), String> {
    if try_focus_codex_process() {
        return Ok(());
    }

    hidden_command("cmd")
        .args(["/C", "start", "", "Codex"])
        .spawn()
        .map_err(|error| format!("Failed to focus Codex: {error}"))?;
    Ok(())
}

pub fn focus_cursor_app() -> Result<(), String> {
    if try_focus_cursor_process() {
        return Ok(());
    }

    hidden_command("cmd")
        .args(["/C", "start", "", "Cursor"])
        .spawn()
        .map_err(|error| format!("Failed to focus Cursor: {error}"))?;
    Ok(())
}

/// Activate an already-running Codex Desktop window without launching a new
/// instance. Mirrors macOS `activate_codex_app` (`launch_if_needed = false`).
///
/// The approval fallback (`restore_focus_after_approval`) must NOT spawn Codex —
/// doing so re-launched Codex on every approval resolution when no titled Codex
/// window was found (e.g. Codex minimized to tray, or only the CLI running),
/// producing the "Codex keeps popping up" loop on Windows.
pub fn activate_codex_app() -> Result<(), String> {
    let _ = try_focus_codex_process();
    Ok(())
}

/// Activate an already-running Claude Desktop window without launching a new
/// instance. See `activate_codex_app` for rationale.
pub fn activate_claude_app() -> Result<(), String> {
    let _ = try_focus_claude_process();
    Ok(())
}

pub fn detect_cursor_session_host_from_peer_pid(pid: u32) -> SessionHost {
    if is_cursor_process_pid(pid) {
        return SessionHost::CursorIde;
    }
    SessionHost::Unknown
}

pub fn is_cursor_app_running() -> bool {
    super::command_output_with_timeout(
        hidden_command("tasklist").args(["/FI", "IMAGENAME eq Cursor.exe", "/NH"]),
        std::time::Duration::from_secs(2),
    )
    .map(|output| {
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line.contains("Cursor.exe"))
    })
    .unwrap_or(false)
}

fn is_cursor_process_pid(pid: u32) -> bool {
    super::command_output_with_timeout(
        hidden_command("tasklist").args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"]),
        std::time::Duration::from_secs(2),
    )
    .map(|output| String::from_utf8_lossy(&output.stdout).contains("Cursor.exe"))
    .unwrap_or(false)
}

fn try_focus_claude_process() -> bool {
    try_focus_process_by_title("Claude")
}

fn try_focus_codex_process() -> bool {
    try_focus_process_by_title("Codex")
}

fn try_focus_cursor_process() -> bool {
    try_focus_process_by_title("Cursor")
}

/// Find the first visible top-level window whose title contains `app_name`.
///
/// Pure query — does **not** call `ShowWindow`/`SetForegroundWindow`. Detection
/// predicates (`is_*_desktop_app_running`, `detect_*_session_host`) must use this
/// rather than the focus variant: the old implementation foregrounded the matched
/// window as a side effect of "is it running?", which yanked Codex/Claude to the
/// front on every snapshot build and hook event and made them appear to keep
/// popping up (see `show_main_window_for_approval` + 10s auto-archive loop).
fn find_window_by_title(app_name: &'static str) -> Option<windows::Win32::Foundation::HWND> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, IsWindowVisible};

    struct Search {
        app_name: &'static str,
        found: Option<HWND>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let search = &mut *(lparam.0 as *mut Search);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut buffer = [0u16; 256];
        let length = GetWindowTextW(hwnd, &mut buffer);
        if length > 0 {
            let title = String::from_utf16_lossy(&buffer[..length as usize]);
            if title.contains(search.app_name) {
                search.found = Some(hwnd);
                return BOOL(0);
            }
        }
        BOOL(1)
    }

    let mut search = Search {
        app_name,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut search as *mut _ as isize));
    }
    search.found
}

/// Pure existence check (no focus side effect) for detection predicates.
fn window_exists_by_title(app_name: &'static str) -> bool {
    find_window_by_title(app_name).is_some()
}

fn codex_desktop_window_exists() -> bool {
    window_exists_by_title("Codex")
}

fn claude_desktop_window_exists() -> bool {
    window_exists_by_title("Claude")
}

fn zcode_desktop_window_exists() -> bool {
    window_exists_by_title("ZCode")
}

fn try_focus_zcode_process() -> bool {
    try_focus_process_by_title("ZCode")
}

pub fn focus_zcode_app() -> Result<(), String> {
    if try_focus_zcode_process() {
        return Ok(());
    }

    hidden_command("cmd")
        .args(["/C", "start", "", "ZCode"])
        .spawn()
        .map_err(|error| format!("Failed to focus ZCode: {error}"))?;
    Ok(())
}

/// Activate an already-running ZCode window without launching a new instance.
/// See `activate_codex_app` for rationale.
pub fn activate_zcode_app() -> Result<(), String> {
    let _ = try_focus_zcode_process();
    Ok(())
}

/// Focus an existing window whose title contains `app_name`. Returns false if
/// none is found. This is the side-effectful variant — only call from paths that
/// intentionally bring the app to the front (Open button, approval activate).
fn try_focus_process_by_title(app_name: &'static str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_RESTORE};

    let Some(hwnd) = find_window_by_title(app_name) else {
        return false;
    };
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd).as_bool()
    }
}

pub fn finish_show_for_approval(window: &WebviewWindow, app: &AppHandle, request_focus: bool) {
    let window = window.clone();
    let app = app.clone();
    let _ = window.clone().run_on_main_thread(move || {
        show_island_on_top(&window);
        if request_focus {
            remember_foreground_window(&app);
            set_force_interactive(&window, true);
            let _ = window.set_focus();
        }
    });
}

pub fn open_in_terminal(cwd: &str) -> Result<(), String> {
    if try_windows_terminal(cwd) {
        return Ok(());
    }

    hidden_command("cmd")
        .args(["/C", "start", "", "cmd", "/k", &format!("cd /d \"{cwd}\"")])
        .spawn()
        .map_err(|error| format!("Failed to open terminal: {error}"))?;
    Ok(())
}

fn try_windows_terminal(cwd: &str) -> bool {
    Command::new("wt.exe")
        .args(["-w", "0", "nt", "-d", cwd])
        .spawn()
        .is_ok()
}

fn work_area_top_from_hwnd(window: &WebviewWindow) -> Option<f64> {
    let hwnd = window_hwnd(window)?;
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.0.is_null() {
            return None;
        }

        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if !GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() {
            return None;
        }

        let scale_factor = window.scale_factor().ok()?;
        Some(info.monitorInfo.rcWork.top as f64 / scale_factor)
    }
}

fn window_hwnd(window: &WebviewWindow) -> Option<windows::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(raw) => {
            Some(windows::Win32::Foundation::HWND(raw.hwnd.get() as *mut _))
        }
        _ => None,
    }
}

// ─── Native drag-out of staged files ───────────────────────────────────────

/// Begin a native drag of staged files out of the island. `SHDoDragDrop`
/// pumps its own modal loop on the calling (main) thread and blocks until the
/// drag ends; copy-only, the staged files are never moved. Returns false when
/// the shell refuses (no STA, bad paths) — the clipboard button stays as the
/// fallback.
pub fn begin_staged_files_drag(window: &WebviewWindow, paths: &[String]) -> bool {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::S_OK;
    use windows::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, IBindCtx, IDataObject, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::Ole::{IDropSource, DROPEFFECT_COPY};
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{
        BHID_DataObject, ILFree, SHCreateShellItemArrayFromIDLists, SHDoDragDrop,
        SHParseDisplayName,
    };

    if paths.is_empty() {
        return false;
    }
    // Drag sources need COM STA. The island event loop already initialized
    // it (S_FALSE); balance only the refcount we took ourselves.
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if hr.is_err() {
        return false;
    }
    let owned_init = hr == S_OK;

    let mut started = false;
    unsafe {
        let mut pidls: Vec<*const ITEMIDLIST> = Vec::with_capacity(paths.len());
        for path in paths {
            let wide = HSTRING::from(path);
            let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
            if SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut pidl, 0, None).is_ok()
                && !pidl.is_null()
            {
                pidls.push(pidl);
            }
        }
        if !pidls.is_empty() {
            // The item array copies the pidls, but freeing after the drag is
            // the simplest lifetime that cannot race the modal loop.
            if let Ok(array) = SHCreateShellItemArrayFromIDLists(&pidls) {
                if let Ok(data_object) =
                    array.BindToHandler::<Option<&IBindCtx>, IDataObject>(None, &BHID_DataObject)
                {
                    let hwnd = window_hwnd(window).unwrap_or_default();
                    started =
                        SHDoDragDrop(hwnd, &data_object, None::<&IDropSource>, DROPEFFECT_COPY)
                            .is_ok();
                }
            }
        }
        for pidl in &pidls {
            ILFree(Some(*pidl));
        }
        if owned_init {
            CoUninitialize();
        }
    }
    started
}
