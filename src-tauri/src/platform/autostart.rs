//! Platform-specific launch-at-login registration.

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AutostartStatus {
    Enabled,
    Disabled,
    #[cfg(target_os = "macos")]
    RequiresApproval,
    #[cfg(target_os = "macos")]
    Unavailable,
}

impl From<bool> for AutostartStatus {
    fn from(enabled: bool) -> Self {
        if enabled {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }
}

pub fn status() -> Result<AutostartStatus, String> {
    platform_impl::status()
}

pub fn open_login_items_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if objc2::available!(macos = 13.0) {
        unsafe { objc2_service_management::SMAppService::openSystemSettingsLoginItems() };
        return Ok(());
    }
    Err("Login Items settings are unavailable".into())
}

pub fn enable() -> Result<(), String> {
    platform_impl::enable()
}

pub fn disable() -> Result<(), String> {
    platform_impl::disable()
}

/// Remove broken LaunchAgent plists left by the old autostart plugin.
pub fn migrate_legacy_if_needed() {
    platform_impl::migrate_legacy_if_needed();
}

#[cfg(target_os = "macos")]
mod platform_impl {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use objc2::rc::Retained;
    use objc2_foundation::NSError;
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    use super::AutostartStatus;

    const BUNDLE_ID: &str = "com.atoll.agentisland";
    const LEGACY_LAUNCH_AGENT: &str = "Atoll.plist";
    const OPEN_LAUNCH_AGENT: &str = "com.atoll.agentisland.login.plist";

    fn launch_agents_dir() -> Option<PathBuf> {
        dirs::home_dir().map(|home| home.join("Library/LaunchAgents"))
    }

    fn legacy_plist_path() -> Option<PathBuf> {
        launch_agents_dir().map(|dir| dir.join(LEGACY_LAUNCH_AGENT))
    }

    fn open_plist_path() -> Option<PathBuf> {
        launch_agents_dir().map(|dir| dir.join(OPEN_LAUNCH_AGENT))
    }

    fn gui_launchctl_domain() -> String {
        let uid = Command::new("id")
            .arg("-u")
            .output()
            .ok()
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .map(|value| value.trim().to_string())
            .unwrap_or_else(|| "501".into());
        format!("gui/{uid}")
    }

    fn bootout_launch_agent(path: &Path) {
        let Some(path) = path.to_str() else {
            return;
        };
        let _ = Command::new("launchctl")
            .args(["bootout", &gui_launchctl_domain(), path])
            .output();
    }

    fn remove_launch_agent(path: &Path) -> Result<(), String> {
        if !path.exists() {
            return Ok(());
        }
        bootout_launch_agent(path);
        fs::remove_file(path).map_err(|error| error.to_string())
    }

    fn remove_legacy_launch_agent() -> Result<(), String> {
        if let Some(path) = legacy_plist_path() {
            remove_launch_agent(&path)?;
        }
        Ok(())
    }

    fn remove_open_launch_agent() -> Result<(), String> {
        if let Some(path) = open_plist_path() {
            remove_launch_agent(&path)?;
        }
        Ok(())
    }

    fn is_app_executable(exe: &Path) -> bool {
        let Some(macos) = exe.parent() else {
            return false;
        };
        let Some(contents) = macos.parent() else {
            return false;
        };
        macos.ends_with("MacOS")
            && contents.ends_with("Contents")
            && contents
                .parent()
                .and_then(Path::extension)
                .is_some_and(|ext| ext == "app")
    }

    fn running_from_app_bundle() -> bool {
        std::env::current_exe().is_ok_and(|exe| is_app_executable(&exe))
    }

    fn legacy_points_to_broken_target(path: &Path) -> bool {
        let Ok(contents) = fs::read_to_string(path) else {
            return false;
        };
        contents.contains("/target/debug/")
            || contents.contains("/target/release/")
            || (!contents.contains(".app") && contents.contains("<string>/"))
    }

    fn main_service() -> Retained<SMAppService> {
        unsafe { SMAppService::mainAppService() }
    }

    fn service_status(status: SMAppServiceStatus) -> AutostartStatus {
        match status {
            SMAppServiceStatus::Enabled => AutostartStatus::Enabled,
            // On first registration macOS can return NotFound for a valid signed
            // bundle with no login record yet. Allow an explicit register request.
            SMAppServiceStatus::NotRegistered | SMAppServiceStatus::NotFound => {
                AutostartStatus::Disabled
            }
            SMAppServiceStatus::RequiresApproval => AutostartStatus::RequiresApproval,
            _ => AutostartStatus::Unavailable,
        }
    }

    fn format_service_error(error: Retained<NSError>) -> String {
        format!(
            "{} ({} {})",
            error.localizedDescription(),
            error.domain(),
            error.code()
        )
    }

    fn write_open_launch_agent() -> Result<(), String> {
        let path = open_plist_path().ok_or_else(|| "home directory unavailable".to_string())?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        }

        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{BUNDLE_ID}.login</string>
  <key>ProgramArguments</key>
  <array>
    <string>/usr/bin/open</string>
    <string>-b</string>
    <string>{BUNDLE_ID}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>LimitLoadToSessionType</key>
  <array>
    <string>Aqua</string>
  </array>
</dict>
</plist>
"#
        );
        fs::write(&path, plist).map_err(|error| error.to_string())
    }

    pub fn migrate_legacy_if_needed() {
        if let Some(path) = legacy_plist_path() {
            if path.exists() && legacy_points_to_broken_target(&path) {
                let _ = remove_legacy_launch_agent();
            }
        }
    }

    pub fn status() -> Result<AutostartStatus, String> {
        if !running_from_app_bundle() {
            return Ok(AutostartStatus::Unavailable);
        }
        if objc2::available!(macos = 13.0) {
            return Ok(service_status(unsafe { main_service().status() }));
        }
        Ok(open_plist_path().is_some_and(|path| path.exists()).into())
    }

    pub fn enable() -> Result<(), String> {
        if !running_from_app_bundle() {
            return Err("Launch at login requires Atoll.app".into());
        }
        if objc2::available!(macos = 13.0) {
            let service = main_service();
            // Preserve any working legacy registration if the system rejects the new one.
            unsafe {
                if service.status() != SMAppServiceStatus::Enabled {
                    service
                        .registerAndReturnError()
                        .map_err(format_service_error)?;
                }
                if service.status() != SMAppServiceStatus::Enabled {
                    return Ok(()); // The caller reads back the pending approval state.
                }
            }
            remove_open_launch_agent()?;
        } else {
            write_open_launch_agent()?;
        }
        remove_legacy_launch_agent()
    }

    pub fn disable() -> Result<(), String> {
        if objc2::available!(macos = 13.0) {
            let service = main_service();
            unsafe {
                if matches!(
                    service.status(),
                    SMAppServiceStatus::Enabled | SMAppServiceStatus::RequiresApproval
                ) {
                    service
                        .unregisterAndReturnError()
                        .map_err(format_service_error)?;
                }
            }
        }
        remove_legacy_launch_agent()?;
        remove_open_launch_agent()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn reports_only_authorized_login_items_as_enabled() {
            assert_eq!(
                service_status(SMAppServiceStatus::Enabled),
                AutostartStatus::Enabled
            );
            assert_eq!(
                service_status(SMAppServiceStatus::NotRegistered),
                AutostartStatus::Disabled
            );
            assert_eq!(
                service_status(SMAppServiceStatus::RequiresApproval),
                AutostartStatus::RequiresApproval
            );
        }

        #[test]
        fn missing_login_record_allows_first_registration() {
            let status = service_status(SMAppServiceStatus::NotFound);
            assert_eq!(serde_json::to_value(status).unwrap(), "disabled");
            assert_eq!(
                service_status(SMAppServiceStatus(99)),
                AutostartStatus::Unavailable
            );
        }

        #[test]
        fn recognizes_bundle_structure_without_matching_unrelated_parent_paths() {
            assert!(is_app_executable(Path::new(
                "/Applications/Atoll.app/Contents/MacOS/atoll"
            )));
            assert!(!is_app_executable(Path::new(
                "/tmp/dev.app/target/debug/atoll"
            )));
            assert!(!is_app_executable(Path::new("/tmp/target/release/atoll")));
        }
    }
}

#[cfg(target_os = "windows")]
mod platform_impl {
    use auto_launch::{AutoLaunch, AutoLaunchBuilder};
    use std::env::current_exe;

    fn manager() -> Result<AutoLaunch, String> {
        let app_path = current_exe().map_err(|error| error.to_string())?;
        AutoLaunchBuilder::new()
            .set_app_name("Atoll")
            .set_app_path(&app_path.display().to_string())
            .build()
            .map_err(|error| error.to_string())
    }

    pub fn migrate_legacy_if_needed() {}

    pub fn status() -> Result<super::AutostartStatus, String> {
        manager()?
            .is_enabled()
            .map(Into::into)
            .map_err(|error| error.to_string())
    }

    pub fn enable() -> Result<(), String> {
        manager()?.enable().map_err(|error| error.to_string())
    }

    pub fn disable() -> Result<(), String> {
        manager()?.disable().map_err(|error| error.to_string())
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform_impl {
    pub fn migrate_legacy_if_needed() {}

    pub fn status() -> Result<super::AutostartStatus, String> {
        Ok(super::AutostartStatus::Disabled)
    }

    pub fn enable() -> Result<(), String> {
        Err("Launch at login is not supported on this platform.".into())
    }

    pub fn disable() -> Result<(), String> {
        Ok(())
    }
}
