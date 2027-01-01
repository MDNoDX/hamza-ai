//! Mac metrics, read from the system each time (never cached guesses): CPU, memory, swap,
//! memory pressure, the data volume and the battery. Readers that can fail independently
//! (battery, pressure) report `None` instead of a made-up value.

pub mod alert;
pub mod files;
pub mod installed;
pub mod launch;
pub mod notify;
pub mod permissions;
pub mod picker;
pub mod processes;
#[cfg(any(windows, test))]
mod start_menu;
pub mod storage;

use std::path::Path;
#[cfg(not(windows))]
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, RefreshKind, System};

#[derive(Debug, thiserror::Error)]
pub enum SystemError {
    #[error("system metrics are not available: {0}")]
    Unavailable(String),
}

/// macOS memory pressure (`kern.memorystatus_vm_pressure_level`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Pressure {
    Normal,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerSource {
    Ac,
    Battery,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
    pub source: PowerSource,
    /// macOS's own estimate; `None` while it is still calculating.
    pub minutes_remaining: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Volume {
    pub mount_point: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MacMetrics {
    /// Whole-machine CPU use over the last interval; `None` until two samples exist.
    pub cpu_percent: Option<f32>,
    pub cpu_cores: usize,
    /// 1, 5 and 15-minute load averages.
    pub load: Option<[f64; 3]>,
    pub memory_total_bytes: u64,
    pub memory_available_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub pressure: Option<Pressure>,
    pub volume: Option<Volume>,
    pub battery: Option<Battery>,
    pub uptime_seconds: Option<u64>,
}

/// Keeps one `System` so CPU use is a real difference between two samples.
pub struct MetricsReader {
    sys: Mutex<(System, Instant)>,
}

impl std::fmt::Debug for MetricsReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MetricsReader").finish_non_exhaustive()
    }
}

fn refresh_kind() -> RefreshKind {
    RefreshKind::nothing()
        .with_cpu(CpuRefreshKind::nothing().with_usage())
        .with_memory(MemoryRefreshKind::everything())
}

impl MetricsReader {
    pub fn new() -> Result<Self, SystemError> {
        let sys = System::new_with_specifics(refresh_kind())
            .map_err(|e| SystemError::Unavailable(e.to_string()))?;
        Ok(Self {
            sys: Mutex::new((sys, Instant::now())),
        })
    }

    pub fn read(&self) -> Result<MacMetrics, SystemError> {
        let mut g = self.sys.lock().unwrap_or_else(|p| p.into_inner());
        let (sys, first_sample) = &mut *g;
        let since_first = first_sample.elapsed();
        sys.refresh_specifics(refresh_kind());
        // Before the minimum interval has passed since the first sample the value is not a
        // measurement yet.
        let cpu_percent = (since_first
            >= sysinfo::MINIMUM_CPU_UPDATE_INTERVAL.max(Duration::from_millis(200)))
        .then(|| sys.global_cpu_usage());
        let metrics = MacMetrics {
            cpu_percent,
            cpu_cores: sys.cpus().len(),
            load: System::load_average()
                .ok()
                .map(|l| [l.one, l.five, l.fifteen]),
            memory_total_bytes: sys.total_memory(),
            memory_available_bytes: sys.available_memory(),
            swap_total_bytes: sys.total_swap(),
            swap_used_bytes: sys.used_swap(),
            pressure: read_pressure(),
            volume: read_volume(),
            battery: read_battery(),
            uptime_seconds: System::uptime().ok(),
        };
        Ok(metrics)
    }
}

/// The volume user data lives on (the home folder's drive on Windows, the APFS data volume on
/// macOS, else `/`).
fn read_volume() -> Option<Volume> {
    let disks = Disks::new_with_refreshed_list().ok()?;
    let pick = |mp: &str| disks.iter().find(|d| d.mount_point() == Path::new(mp));
    let d = if cfg!(windows) {
        let home = std::env::home_dir()?;
        disks.iter().find(|d| home.starts_with(d.mount_point()))
    } else {
        pick("/System/Volumes/Data").or_else(|| pick("/"))
    }?;
    Some(Volume {
        mount_point: d.mount_point().display().to_string(),
        total_bytes: d.total_space(),
        available_bytes: d.available_space(),
    })
}

#[cfg(not(windows))]
fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(not(windows))]
fn read_pressure() -> Option<Pressure> {
    parse_pressure(&run(
        "/usr/sbin/sysctl",
        &["-n", "kern.memorystatus_vm_pressure_level"],
    )?)
}

/// Windows has no such level; `None` is shown as "not reported".
#[cfg(windows)]
fn read_pressure() -> Option<Pressure> {
    None
}

#[cfg(not(windows))]
fn read_battery() -> Option<Battery> {
    parse_pmset(&run("/usr/bin/pmset", &["-g", "batt"])?)
}

#[cfg(windows)]
fn read_battery() -> Option<Battery> {
    use starship_battery::{Manager, State, units};
    let battery = Manager::new().ok()?.batteries().ok()?.next()?.ok()?;
    let percent = battery.state_of_charge().get::<units::ratio::percent>();
    let state = battery.state();
    Some(Battery {
        percent: percent.round().clamp(0.0, 100.0) as u8,
        charging: state == State::Charging,
        source: if state == State::Discharging {
            PowerSource::Battery
        } else {
            PowerSource::Ac
        },
        minutes_remaining: battery
            .time_to_empty()
            .map(|t| t.get::<units::time::minute>() as u32),
    })
}

pub fn parse_pressure(s: &str) -> Option<Pressure> {
    match s.trim() {
        "1" => Some(Pressure::Normal),
        "2" => Some(Pressure::Warning),
        "4" => Some(Pressure::Critical),
        _ => None,
    }
}

/// Parse `pmset -g batt`. Macs without a battery have no `InternalBattery` line → `None`.
pub fn parse_pmset(s: &str) -> Option<Battery> {
    let source = if s.contains("'AC Power'") {
        PowerSource::Ac
    } else {
        PowerSource::Battery
    };
    let line = s.lines().find(|l| l.contains("InternalBattery"))?;
    let after_tab = line.split('\t').nth(1).unwrap_or(line);
    let mut parts = after_tab.split(';').map(str::trim);
    let percent: u8 = parts.next()?.trim_end_matches('%').trim().parse().ok()?;
    let state = parts.next().unwrap_or("");
    let charging = state == "charging" || state == "finishing charge";
    let rest = parts.next().unwrap_or("");
    let minutes_remaining = rest
        .split_whitespace()
        .next()
        .and_then(|t| t.split_once(':'))
        .and_then(|(h, m)| Some(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?))
        .filter(|_| rest.contains("remaining"));
    Some(Battery {
        percent: percent.min(100),
        charging,
        source,
        minutes_remaining,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pmset_on_battery_charging_and_desktop() {
        let on_battery = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=24838243)\t76%; discharging; 4:12 remaining present: true\n";
        assert_eq!(
            parse_pmset(on_battery),
            Some(Battery {
                percent: 76,
                charging: false,
                source: PowerSource::Battery,
                minutes_remaining: Some(252),
            })
        );
        let charging = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t41%; charging; (no estimate) present: true\n";
        let b = parse_pmset(charging).unwrap();
        assert!(b.charging && b.source == PowerSource::Ac && b.minutes_remaining.is_none());
        let full = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t100%; charged; 0:00 remaining present: true\n";
        assert_eq!(parse_pmset(full).unwrap().percent, 100);
        assert_eq!(
            parse_pmset("Now drawing from 'AC Power'\n"),
            None,
            "desktop Mac"
        );
        assert_eq!(parse_pmset("garbage"), None);
    }

    #[test]
    fn pressure_levels() {
        assert_eq!(parse_pressure("1\n"), Some(Pressure::Normal));
        assert_eq!(parse_pressure("2"), Some(Pressure::Warning));
        assert_eq!(parse_pressure("4"), Some(Pressure::Critical));
        assert_eq!(parse_pressure("x"), None);
    }

    /// Reads this machine (read-only; no prompts). Values must be plausible, not exact.
    #[test]
    fn reads_this_mac() {
        let r = MetricsReader::new().unwrap();
        let first = r.read().unwrap();
        assert_eq!(first.cpu_percent, None, "no CPU value before two samples");
        assert!(first.cpu_cores >= 1);
        assert!(first.memory_total_bytes > 1 << 30);
        assert!(first.memory_available_bytes <= first.memory_total_bytes);
        let v = first.volume.expect("the volume of the home folder");
        assert!(v.available_bytes <= v.total_bytes && v.total_bytes > 0);
        assert_eq!(first.pressure.is_some(), cfg!(target_os = "macos"));
        std::thread::sleep(Duration::from_millis(250));
        let second = r.read().unwrap();
        let cpu = second.cpu_percent.expect("CPU after two samples");
        assert!((0.0..=100.0).contains(&cpu));
    }
}
