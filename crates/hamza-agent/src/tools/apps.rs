//! `apps_list` (capability `system.processes`, READ_ONLY) and `app_quit` (capability `mac.apps`,
//! MODIFYING): see running apps and the busiest processes, and politely ask one app to quit
//! (like ⌘Q; it may ask to save). HAMZA never force-quits.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use hamza_policy::{Origin, RiskLevel, Target};
use hamza_system::installed;
use hamza_system::processes::{self, ProcessReader, ProcessSnapshot};
use serde_json::{Value, json};

use crate::tool::{Tool, ToolContext, ToolDescriptor, ToolError, ToolOutput, ToolPreview};

fn mb(bytes: u64) -> u64 {
    bytes / 1_000_000
}

fn pct(v: f32) -> f64 {
    (f64::from(v) * 10.0).round() / 10.0
}

/// The model-facing JSON.
pub fn processes_json(s: &ProcessSnapshot) -> Value {
    json!({
        "apps": s.apps.iter().map(|a| json!({
            "name": a.name,
            "bundleId": a.bundle_id,
            "pid": a.pid,
            "active": a.active,
            "cpuPercent": a.cpu_percent.map(pct),
            "memoryMb": a.memory_bytes.map(mb),
            "canQuit": a.can_quit,
        })).collect::<Vec<_>>(),
        "busiestProcesses": s.processes.iter().map(|p| json!({
            "name": p.name,
            "pid": p.pid,
            "cpuPercent": pct(p.cpu_percent),
            "memoryMb": mb(p.memory_bytes),
            "mine": p.mine,
        })).collect::<Vec<_>>(),
        "totalProcesses": s.total_processes,
    })
}

pub struct AppsListTool {
    descriptor: ToolDescriptor,
    reader: Arc<ProcessReader>,
}

impl AppsListTool {
    pub fn new(reader: Arc<ProcessReader>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "apps_list".into(),
                capability: "system.processes".into(),
                description: "List the apps running on the user's Mac and the busiest \
                              processes, with CPU (percent of one core, as Activity Monitor \
                              shows it) and memory in MB. Read-only. Use it before suggesting \
                              which app to quit."
                    .into(),
                input_schema: json!({"type": "object", "properties": {},
                                     "additionalProperties": false}),
                risk: RiskLevel::ReadOnly,
                timeout: Duration::from_secs(10),
                retry_safe: true,
                cancellable: true,
                heavy: false,
            },
            reader,
        }
    }
}

#[async_trait]
impl Tool for AppsListTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn targets(&self, _input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(Vec::new())
    }

    fn preview(&self, _input: &Value) -> ToolPreview {
        ToolPreview {
            summary: "List running apps and busy processes (nothing is changed).".into(),
            details: Vec::new(),
            targets: Vec::new(),
        }
    }

    async fn execute(&self, _input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        if ctx.is_cancelled() {
            return Err(ToolError::Cancelled);
        }
        let reader = self.reader.clone();
        let s = tokio::task::spawn_blocking(move || reader.snapshot(processes::TOP_PROCESSES))
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(ToolOutput {
            content: processes_json(&s),
            // Process and app names are chosen by whoever wrote the program: data only.
            origin: Origin::External,
            summary: format!(
                "{} apps open, {} processes",
                s.apps.len(),
                s.total_processes
            ),
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        match output.content.get("totalProcesses").and_then(Value::as_u64) {
            Some(n) if n > 0 => Ok(()),
            _ => Err(ToolError::VerifyFailed("no processes in output".into())),
        }
    }
}

pub struct AppQuitTool {
    descriptor: ToolDescriptor,
}

impl Default for AppQuitTool {
    fn default() -> Self {
        Self::new()
    }
}

impl AppQuitTool {
    pub fn new() -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "app_quit".into(),
                capability: "mac.apps".into(),
                description: "Ask one running app to quit, like pressing ⌘Q: the app may ask \
                              the user to save, or refuse. Use the pid and bundleId exactly as \
                              apps_list gave them. Always needs the user's approval. Never \
                              force-quits; Finder, Dock and HAMZA itself are refused."
                    .into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["pid", "bundleId"],
                    "additionalProperties": false,
                    "properties": {
                        "pid": {"type": "integer", "minimum": 2, "maximum": 4194304},
                        "bundleId": {"type": "string", "minLength": 3, "maxLength": 255}
                    }
                }),
                risk: RiskLevel::Modifying,
                timeout: Duration::from_secs(10),
                retry_safe: false,
                cancellable: false,
                heavy: false,
            },
        }
    }
}

fn quit_args(input: &Value) -> Result<(u32, String), ToolError> {
    let pid = input
        .get("pid")
        .and_then(Value::as_u64)
        .and_then(|p| u32::try_from(p).ok())
        .ok_or_else(|| ToolError::InvalidInput("missing pid".into()))?;
    let bundle = input
        .get("bundleId")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::InvalidInput("missing bundleId".into()))?;
    if !bundle
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err(ToolError::InvalidInput("bad bundle id".into()));
    }
    if !processes::quittable(Some(bundle)) {
        return Err(ToolError::InvalidInput("this app is protected".into()));
    }
    Ok((pid, bundle.to_owned()))
}

#[async_trait]
impl Tool for AppQuitTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn targets(&self, input: &Value) -> Result<Vec<Target>, ToolError> {
        let (_, bundle) = quit_args(input)?;
        Ok(vec![Target::Identifier(bundle)])
    }

    fn preview(&self, input: &Value) -> ToolPreview {
        let (pid, bundle) = quit_args(input).unwrap_or_default();
        ToolPreview {
            summary: format!(
                "Ask {bundle} (process {pid}) to quit, like ⌘Q. It may ask you to save."
            ),
            details: Vec::new(),
            targets: vec![bundle],
        }
    }

    async fn execute(&self, input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        if ctx.is_cancelled() {
            return Err(ToolError::Cancelled);
        }
        let (pid, bundle) = quit_args(&input)?;
        let b = bundle.clone();
        let delivered = tokio::task::spawn_blocking(move || processes::request_quit(pid, &b))
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(ToolOutput {
            content: json!({"bundleId": bundle, "pid": pid, "quitRequested": delivered}),
            origin: Origin::ToolTrusted,
            summary: if delivered {
                format!("Asked {bundle} to quit")
            } else {
                format!("{bundle} did not accept the quit request")
            },
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        match output.content.get("quitRequested").and_then(Value::as_bool) {
            Some(true) => Ok(()),
            _ => Err(ToolError::VerifyFailed(
                "the app did not accept the quit request".into(),
            )),
        }
    }
}

pub struct AppsInstalledTool {
    descriptor: ToolDescriptor,
    home: PathBuf,
}

impl AppsInstalledTool {
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "apps_installed".into(),
                capability: "system.processes".into(),
                description: "List the apps installed on the user's Mac (Applications folders): \
                              name, bundleId and version. Optional `query` filters by name or \
                              bundle id. Read-only. Use it to find the bundleId for app_open."
                    .into(),
                input_schema: json!({
                    "type": "object",
                    "additionalProperties": false,
                    "properties": {
                        "query": {"type": "string", "maxLength": 100}
                    }
                }),
                risk: RiskLevel::ReadOnly,
                timeout: Duration::from_secs(10),
                retry_safe: true,
                cancellable: true,
                heavy: false,
            },
            home: home.into(),
        }
    }
}

#[async_trait]
impl Tool for AppsInstalledTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn targets(&self, _input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(Vec::new())
    }

    fn preview(&self, _input: &Value) -> ToolPreview {
        ToolPreview {
            summary: "List installed apps (nothing is changed).".into(),
            details: Vec::new(),
            targets: Vec::new(),
        }
    }

    async fn execute(&self, input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        if ctx.is_cancelled() {
            return Err(ToolError::Cancelled);
        }
        let query = input
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_lowercase();
        let roots = installed::app_roots(&self.home);
        let apps = tokio::task::spawn_blocking(move || installed::installed_apps(&roots))
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        let matching: Vec<_> = apps
            .iter()
            .filter(|a| {
                query.is_empty()
                    || a.name.to_lowercase().contains(&query)
                    || a.bundle_id.to_lowercase().contains(&query)
            })
            .take(60)
            .map(|a| json!({"name": a.name, "bundleId": a.bundle_id, "version": a.version}))
            .collect();
        Ok(ToolOutput {
            summary: format!("{} installed apps, {} shown", apps.len(), matching.len()),
            content: json!({"apps": matching, "installedTotal": apps.len()}),
            // Names come from the apps' own bundles: data only.
            origin: Origin::External,
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        match output.content.get("apps") {
            Some(Value::Array(_)) => Ok(()),
            _ => Err(ToolError::VerifyFailed("no app list in output".into())),
        }
    }
}

pub struct AppOpenTool {
    descriptor: ToolDescriptor,
    home: PathBuf,
}

impl AppOpenTool {
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "app_open".into(),
                // Its own capability, so grants for opening and quitting never mix.
                capability: "mac.open".into(),
                description: "Open (or bring forward) one installed app by its bundleId from \
                              apps_installed. Needs the user's approval unless they allowed \
                              this app before."
                    .into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["bundleId"],
                    "additionalProperties": false,
                    "properties": {
                        "bundleId": {"type": "string", "minLength": 3, "maxLength": 255}
                    }
                }),
                risk: RiskLevel::Low,
                timeout: Duration::from_secs(20),
                retry_safe: true,
                cancellable: false,
                heavy: false,
            },
            home: home.into(),
        }
    }
}

fn open_arg(input: &Value) -> Result<String, ToolError> {
    let id = input
        .get("bundleId")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::InvalidInput("missing bundleId".into()))?;
    if !installed::valid_bundle_id(id) {
        return Err(ToolError::InvalidInput("bad bundle id".into()));
    }
    Ok(id.to_owned())
}

#[async_trait]
impl Tool for AppOpenTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn targets(&self, input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(vec![Target::Identifier(open_arg(input)?)])
    }

    fn preview(&self, input: &Value) -> ToolPreview {
        let id = open_arg(input).unwrap_or_default();
        ToolPreview {
            summary: format!("Open the app {id}."),
            details: Vec::new(),
            targets: vec![id],
        }
    }

    async fn execute(&self, input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        if ctx.is_cancelled() {
            return Err(ToolError::Cancelled);
        }
        let id = open_arg(&input)?;
        let roots = installed::app_roots(&self.home);
        let target = id.clone();
        tokio::task::spawn_blocking(move || {
            installed::open_app(&target, &installed::installed_apps(&roots))
        })
        .await
        .map_err(|e| ToolError::Failed(e.to_string()))?
        .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(ToolOutput {
            content: json!({"bundleId": id, "opened": true}),
            origin: Origin::ToolTrusted,
            summary: format!("Opened {id}"),
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        match output.content.get("opened").and_then(Value::as_bool) {
            Some(true) => Ok(()),
            _ => Err(ToolError::VerifyFailed("the app was not opened".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quit_targets_the_bundle_and_refuses_protected_or_odd_ids() {
        let t = AppQuitTool::new();
        assert_eq!(t.descriptor().risk, RiskLevel::Modifying);
        let ok = json!({"pid": 4242, "bundleId": "com.example.Editor"});
        assert_eq!(
            t.targets(&ok).unwrap(),
            vec![Target::Identifier("com.example.Editor".into())]
        );
        assert!(t.preview(&ok).summary.contains("com.example.Editor"));
        for bad in [
            json!({"pid": 4242, "bundleId": "com.apple.finder"}),
            json!({"pid": 4242, "bundleId": "ai.hamza.desktop"}),
            json!({"pid": 4242, "bundleId": "com.x; rm -rf"}),
            json!({"bundleId": "com.example.Editor"}),
        ] {
            assert!(t.targets(&bad).is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn installed_list_filters_and_open_targets_the_bundle() {
        let home = tempfile::tempdir().unwrap();
        let t = AppsInstalledTool::new(home.path());
        let ctx = ToolContext::new(
            crate::gate::Authorized::for_tests(),
            tokio_util::sync::CancellationToken::new(),
            Vec::new(),
            "c".into(),
            None,
        );
        let out = t
            .execute(json!({"query": "calculator"}), &ctx)
            .await
            .unwrap();
        assert_eq!(out.origin, Origin::External);
        assert!(
            !out.content["apps"].as_array().unwrap().is_empty(),
            "system app found"
        );
        let o = AppOpenTool::new(home.path());
        assert_eq!(o.descriptor().risk, RiskLevel::Low);
        assert_eq!(o.descriptor().capability, "mac.open");
        assert_eq!(
            o.targets(&json!({"bundleId": "com.apple.calculator"}))
                .unwrap(),
            vec![Target::Identifier("com.apple.calculator".into())]
        );
        assert!(o.targets(&json!({"bundleId": "-a Terminal"})).is_err());
    }

    #[tokio::test]
    async fn list_reports_processes_as_external_data() {
        let t = AppsListTool::new(Arc::new(ProcessReader::new().unwrap()));
        assert_eq!(t.descriptor().risk, RiskLevel::ReadOnly);
        let ctx = ToolContext::new(
            crate::gate::Authorized::for_tests(),
            tokio_util::sync::CancellationToken::new(),
            Vec::new(),
            "c".into(),
            None,
        );
        let out = t.execute(json!({}), &ctx).await.unwrap();
        assert_eq!(out.origin, Origin::External);
        t.verify(&json!({}), &out).unwrap();
        assert!(out.content["busiestProcesses"].as_array().unwrap().len() <= 25);
    }
}
