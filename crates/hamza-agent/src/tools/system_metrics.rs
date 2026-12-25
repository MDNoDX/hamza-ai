//! `system_metrics` (capability `system.metrics`, READ_ONLY, no targets).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use hamza_policy::{Origin, RiskLevel, Target};
use hamza_system::{MacMetrics, MetricsReader};
use serde_json::{Value, json};

use crate::tool::{Tool, ToolContext, ToolDescriptor, ToolError, ToolOutput, ToolPreview};

/// Live CPU, memory, swap, memory pressure, disk and battery readings of the user's Mac.
pub struct SystemMetricsTool {
    descriptor: ToolDescriptor,
    reader: Arc<MetricsReader>,
}

impl SystemMetricsTool {
    pub fn new(reader: Arc<MetricsReader>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "system_metrics".into(),
                capability: "system.metrics".into(),
                description: "Read the user's Mac right now: CPU use, load, memory and swap, \
                              macOS memory pressure, free space on the data volume, battery \
                              and uptime. Sizes are in GB (base 1000, as Finder shows them). A \
                              null value means macOS did not report it; say so instead of \
                              guessing."
                    .into(),
                input_schema: json!({"type": "object", "properties": {},
                                     "additionalProperties": false}),
                risk: RiskLevel::ReadOnly,
                timeout: Duration::from_secs(5),
                retry_safe: true,
                cancellable: true,
                heavy: false,
            },
            reader,
        }
    }
}

fn gb(bytes: u64) -> f64 {
    (bytes as f64 / 1e9 * 10.0).round() / 10.0
}

/// Memory in units of 1024, as it is sold: a 16 GB computer must say 16, not 17.2.
fn ram_gb(bytes: u64) -> f64 {
    (bytes as f64 / f64::from(1 << 30) * 10.0).round() / 10.0
}

/// The model-facing JSON: rounded, unit-labelled values; `null` where macOS gave none.
pub fn metrics_json(m: &MacMetrics) -> Value {
    json!({
        "cpuPercent": m.cpu_percent.map(|c| (f64::from(c) * 10.0).round() / 10.0),
        "cpuCores": m.cpu_cores,
        "loadAverage": m.load,
        "memoryTotalGb": ram_gb(m.memory_total_bytes),
        "memoryAvailableGb": ram_gb(m.memory_available_bytes),
        "swapTotalGb": ram_gb(m.swap_total_bytes),
        "swapUsedGb": ram_gb(m.swap_used_bytes),
        "memoryPressure": m.pressure,
        "disk": m.volume.as_ref().map(|v| json!({
            "mountPoint": v.mount_point,
            "totalGb": gb(v.total_bytes),
            "availableGb": gb(v.available_bytes),
        })),
        "battery": m.battery.as_ref().map(|b| json!({
            "percent": b.percent,
            "charging": b.charging,
            "powerSource": b.source,
            "minutesRemaining": b.minutes_remaining,
        })),
        "uptimeHours": m.uptime_seconds.map(|s| (s as f64 / 360.0).round() / 10.0),
    })
}

#[async_trait]
impl Tool for SystemMetricsTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn targets(&self, _input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(Vec::new())
    }

    fn preview(&self, _input: &Value) -> ToolPreview {
        ToolPreview {
            summary: "Read CPU, memory, disk and battery levels (nothing is changed).".into(),
            details: Vec::new(),
            targets: Vec::new(),
        }
    }

    async fn execute(&self, _input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        if ctx.is_cancelled() {
            return Err(ToolError::Cancelled);
        }
        let reader = self.reader.clone();
        // sysinfo and the pmset/sysctl helpers block briefly; keep them off the async workers.
        let m = tokio::task::spawn_blocking(move || reader.read())
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        let summary = format!(
            "CPU {}, {:.1} GB of {:.1} GB memory available",
            m.cpu_percent
                .map_or_else(|| "n/a".to_string(), |c| format!("{c:.0}%")),
            ram_gb(m.memory_available_bytes),
            ram_gb(m.memory_total_bytes),
        );
        Ok(ToolOutput {
            content: metrics_json(&m),
            origin: Origin::ToolTrusted,
            summary,
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        match output.content.get("memoryTotalGb").and_then(Value::as_f64) {
            Some(t) if t > 0.0 => Ok(()),
            _ => Err(ToolError::VerifyFailed(
                "no memory reading in output".into(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::Authorized;
    use hamza_system::{Battery, PowerSource, Pressure, Volume};
    use tokio_util::sync::CancellationToken;

    #[test]
    fn json_is_rounded_and_keeps_missing_values_null() {
        let m = MacMetrics {
            cpu_percent: Some(12.345),
            cpu_cores: 10,
            load: None,
            memory_total_bytes: 17_179_869_184,
            memory_available_bytes: 4_000_000_000,
            swap_total_bytes: 0,
            swap_used_bytes: 0,
            pressure: Some(Pressure::Warning),
            volume: Some(Volume {
                mount_point: "/System/Volumes/Data".into(),
                total_bytes: 494_384_795_648,
                available_bytes: 100_000_000_000,
            }),
            battery: Some(Battery {
                percent: 76,
                charging: false,
                source: PowerSource::Battery,
                minutes_remaining: None,
            }),
            uptime_seconds: Some(5400),
        };
        let j = metrics_json(&m);
        assert_eq!(j["cpuPercent"], 12.3);
        assert_eq!(j["memoryTotalGb"], 16.0);
        assert_eq!(j["memoryPressure"], "warning");
        assert_eq!(j["disk"]["availableGb"], 100.0);
        assert_eq!(j["battery"]["powerSource"], "battery");
        assert!(j["battery"]["minutesRemaining"].is_null());
        assert!(j["loadAverage"].is_null());
        assert_eq!(j["uptimeHours"], 1.5);
    }

    #[tokio::test]
    async fn reads_this_mac() {
        let t = SystemMetricsTool::new(Arc::new(MetricsReader::new().unwrap()));
        let ctx = ToolContext::new(
            Authorized::for_tests(),
            CancellationToken::new(),
            Vec::new(),
            "c".into(),
            None,
        );
        let out = t.execute(json!({}), &ctx).await.unwrap();
        assert_eq!(out.origin, Origin::ToolTrusted);
        t.verify(&json!({}), &out).unwrap();
        assert!(t.targets(&json!({})).unwrap().is_empty());
    }
}
