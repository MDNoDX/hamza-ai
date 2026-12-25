//! Processes and running apps (Phase 7). Reading is free; quitting is a polite request
//! (`NSRunningApplication terminate`, like ⌘Q): the app may ask to save and can refuse. HAMZA
//! never force-quits and never signals processes directly.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System, UpdateKind};

use crate::SystemError;

/// Processes listed by default.
pub const TOP_PROCESSES: usize = 25;

/// Apps HAMZA never asks to quit (system UI, itself).
pub const PROTECTED_BUNDLES: &[&str] = &[
    "ai.hamza.desktop",
    "com.apple.finder",
    "com.apple.dock",
    "com.apple.loginwindow",
    "com.apple.systemuiserver",
    "com.apple.controlcenter",
    "com.apple.WindowManager",
    // Windows: the id is the program's file name.
    "hamza-desktop.exe",
    "explorer.exe",
    "applicationframehost.exe",
    "searchhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "textinputhost.exe",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    /// Percent of one core, as Activity Monitor shows it (can exceed 100).
    pub cpu_percent: f32,
    /// Resident memory ("Real Memory" in Activity Monitor).
    pub memory_bytes: u64,
    /// Runs as the same user as HAMZA.
    pub mine: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppInfo {
    pub pid: u32,
    pub name: String,
    pub bundle_id: Option<String>,
    pub active: bool,
    pub hidden: bool,
    pub cpu_percent: Option<f32>,
    pub memory_bytes: Option<u64>,
    /// HAMZA may ask it to quit (not a protected system app, not HAMZA itself).
    pub can_quit: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProcessSnapshot {
    /// Regular (Dock) apps, biggest memory first.
    pub apps: Vec<AppInfo>,
    /// Busiest processes by CPU, then memory.
    pub processes: Vec<ProcessInfo>,
    pub total_processes: usize,
}

/// Keeps one `System` so per-process CPU use is measured between two refreshes.
pub struct ProcessReader {
    sys: Mutex<(System, Option<Instant>)>,
}

impl std::fmt::Debug for ProcessReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProcessReader").finish_non_exhaustive()
    }
}

fn kind() -> ProcessRefreshKind {
    ProcessRefreshKind::nothing()
        .with_cpu()
        .with_memory()
        .with_user(UpdateKind::OnlyIfNotSet)
}

impl ProcessReader {
    pub fn new() -> Result<Self, SystemError> {
        let sys = System::new_with_specifics(RefreshKind::nothing())
            .map_err(|e| SystemError::Unavailable(e.to_string()))?;
        Ok(Self {
            sys: Mutex::new((sys, None)),
        })
    }

    /// Current processes and apps. The first call (or one after a long pause) takes two samples
    /// ~0.3 s apart so CPU numbers are real.
    pub fn snapshot(&self, top: usize) -> Result<ProcessSnapshot, SystemError> {
        let mut g = self.sys.lock().unwrap_or_else(|p| p.into_inner());
        let (sys, last) = &mut *g;
        let stale = last.is_none_or(|t| t.elapsed() > Duration::from_secs(30));
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind());
        if stale {
            std::thread::sleep(
                sysinfo::MINIMUM_CPU_UPDATE_INTERVAL.max(Duration::from_millis(300)),
            );
            sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind());
        }
        *last = Some(Instant::now());
        let me = sysinfo::get_current_pid()
            .ok()
            .and_then(|p| sys.process(p))
            .and_then(|p| p.user_id().cloned());
        let mut processes: Vec<ProcessInfo> = sys
            .processes()
            .values()
            .map(|p| ProcessInfo {
                pid: p.pid().as_u32(),
                name: p.name().to_string_lossy().into_owned(),
                cpu_percent: p.cpu_usage(),
                memory_bytes: p.memory(),
                mine: me.is_some() && p.user_id() == me.as_ref(),
            })
            .collect();
        let total_processes = processes.len();
        let mut apps = running_apps();
        for a in &mut apps {
            if let Some(p) = sys.process(Pid::from_u32(a.pid)) {
                a.cpu_percent = Some(p.cpu_usage());
                a.memory_bytes = Some(p.memory());
            }
        }
        apps.sort_by(|a, b| {
            b.memory_bytes
                .cmp(&a.memory_bytes)
                .then_with(|| a.name.cmp(&b.name))
        });
        processes.sort_by(|a, b| {
            b.cpu_percent
                .total_cmp(&a.cpu_percent)
                .then_with(|| b.memory_bytes.cmp(&a.memory_bytes))
        });
        processes.truncate(top);
        Ok(ProcessSnapshot {
            apps,
            processes,
            total_processes,
        })
    }
}

/// Whether HAMZA may ask the app with this bundle id to quit.
pub fn quittable(bundle_id: Option<&str>) -> bool {
    bundle_id.is_some_and(|b| !PROTECTED_BUNDLES.iter().any(|p| p.eq_ignore_ascii_case(b)))
}

#[cfg(target_os = "macos")]
fn running_apps() -> Vec<AppInfo> {
    use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};
    let own = std::process::id();
    NSWorkspace::sharedWorkspace()
        .runningApplications()
        .to_vec()
        .into_iter()
        .filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular)
        .filter(|a| !a.isTerminated())
        .filter_map(|a| {
            let pid = u32::try_from(a.processIdentifier()).ok()?;
            let bundle_id = a.bundleIdentifier().map(|s| s.to_string());
            Some(AppInfo {
                pid,
                name: a
                    .localizedName()
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| bundle_id.clone().unwrap_or_default()),
                can_quit: pid != own && quittable(bundle_id.as_deref()),
                bundle_id,
                active: a.isActive(),
                hidden: a.isHidden(),
                cpu_percent: None,
                memory_bytes: None,
            })
        })
        .collect()
}

/// Programs with a window. PowerShell is the way to ask without unsafe calls (about a second).
#[cfg(windows)]
fn running_apps() -> Vec<AppInfo> {
    let out = crate::launch::windows_program(r"System32\WindowsPowerShell\v1.0\powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(
            "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
             Get-Process | Where-Object { $_.MainWindowHandle -ne 0 } | \
             ForEach-Object { ($_.Id, $_.ProcessName, $_.Description) -join [char]9 }",
        )
        .output();
    match out {
        Ok(o) => parse_windows(&String::from_utf8_lossy(&o.stdout), std::process::id()),
        Err(_) => Vec::new(),
    }
}

/// Lines of `pid <tab> program <tab> description`.
#[cfg(any(windows, test))]
fn parse_windows(list: &str, own: u32) -> Vec<AppInfo> {
    list.lines()
        .filter_map(|line| {
            let mut parts = line.trim_end().splitn(3, '\t');
            let pid: u32 = parts.next()?.trim().parse().ok()?;
            let program = parts.next().filter(|p| !p.is_empty())?;
            let description = parts.next().map(str::trim).filter(|d| !d.is_empty());
            let id = format!("{}.exe", program.to_lowercase());
            Some(AppInfo {
                pid,
                name: description.unwrap_or(program).to_owned(),
                can_quit: pid != own && quittable(Some(&id)),
                bundle_id: Some(id),
                active: false,
                hidden: false,
                cpu_percent: None,
                memory_bytes: None,
            })
        })
        .collect()
}

#[cfg(not(any(target_os = "macos", windows)))]
fn running_apps() -> Vec<AppInfo> {
    Vec::new()
}

/// Politely ask the app `pid` to quit, only if it is still the app with `bundle_id` (a reused
/// pid is refused) and HAMZA may quit it. `Ok(true)`: the request was delivered.
#[cfg(target_os = "macos")]
pub fn request_quit(pid: u32, bundle_id: &str) -> Result<bool, SystemError> {
    use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication};
    if pid == std::process::id() || !quittable(Some(bundle_id)) {
        return Err(SystemError::Unavailable("this app is protected".into()));
    }
    let raw = i32::try_from(pid).map_err(|_| SystemError::Unavailable("bad pid".into()))?;
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(raw)
        .ok_or_else(|| SystemError::Unavailable("the app is no longer running".into()))?;
    let same = app
        .bundleIdentifier()
        .is_some_and(|b| b.to_string() == bundle_id);
    if !same || app.activationPolicy() != NSApplicationActivationPolicy::Regular {
        return Err(SystemError::Unavailable(
            "that process is no longer this app".into(),
        ));
    }
    Ok(app.terminate())
}

/// `taskkill` without `/F` posts the same close request as the window's own X button.
#[cfg(windows)]
pub fn request_quit(pid: u32, bundle_id: &str) -> Result<bool, SystemError> {
    if pid == std::process::id() || !quittable(Some(bundle_id)) {
        return Err(SystemError::Unavailable("this app is protected".into()));
    }
    let same = running_apps()
        .iter()
        .any(|a| a.pid == pid && a.can_quit && a.bundle_id.as_deref() == Some(bundle_id));
    if !same {
        return Err(SystemError::Unavailable(
            "that process is no longer this app".into(),
        ));
    }
    crate::launch::windows_program(r"System32\taskkill.exe")
        .args(["/PID", &pid.to_string()])
        .output()
        .map(|o| o.status.success())
        .map_err(|e| SystemError::Unavailable(e.to_string()))
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn request_quit(_pid: u32, _bundle_id: &str) -> Result<bool, SystemError> {
    Err(SystemError::Unavailable("macOS only".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_apps_and_unknown_bundles_are_never_quittable() {
        assert!(!quittable(None));
        assert!(!quittable(Some("ai.hamza.desktop")));
        assert!(!quittable(Some("com.apple.Finder")));
        assert!(quittable(Some("com.apple.Safari")));
        assert!(request_quit(std::process::id(), "com.example.app").is_err());
        assert!(request_quit(1, "com.apple.dock").is_err());
    }

    #[test]
    fn windows_programs_are_listed_and_system_ones_kept() {
        let list = "4242\tnotepad\tNotepad\r\n77\texplorer\tWindows Explorer\r\n9\ttool\t\r\nx\ty\tz\r\n5\tmine\tMe\r\n";
        let apps = parse_windows(list, 5);
        let seen: Vec<_> = apps
            .iter()
            .map(|a| (a.pid, a.name.as_str(), a.can_quit))
            .collect();
        assert_eq!(
            seen,
            [
                (4242, "Notepad", true),
                (77, "Windows Explorer", false),
                (9, "tool", true),
                (5, "Me", false)
            ]
        );
        assert_eq!(apps[0].bundle_id.as_deref(), Some("notepad.exe"));
    }

    #[test]
    fn a_pid_that_is_not_the_named_app_is_refused() {
        // launchd (pid 1) is never a Regular app with this bundle id.
        assert!(request_quit(1, "com.example.not-launchd").is_err());
    }

    #[test]
    fn snapshot_lists_this_process_with_real_numbers() {
        let r = ProcessReader::new().unwrap();
        let s = r.snapshot(10_000).unwrap();
        assert!(s.total_processes > 1);
        let me = s
            .processes
            .iter()
            .find(|p| p.pid == std::process::id())
            .expect("own process listed");
        assert!(me.memory_bytes > 0);
        assert!(me.mine);
        let top = r.snapshot(3).unwrap();
        assert_eq!(top.processes.len(), 3);
        assert!(top.processes[0].cpu_percent >= top.processes[2].cpu_percent);
    }
}
