//! `system_time` (capability `system.time`, READ_ONLY, no targets).

use std::time::Duration;

use async_trait::async_trait;
use chrono::{Datelike, Local, NaiveDate};
use hamza_policy::{Origin, RiskLevel, Target};
use serde_json::{Value, json};

use crate::tool::{Tool, ToolContext, ToolDescriptor, ToolError, ToolOutput, ToolPreview};

/// Current local date/time, UTC offset and the app's name/version.
pub struct SystemTimeTool {
    descriptor: ToolDescriptor,
    app_name: String,
    app_version: String,
}

impl SystemTimeTool {
    pub fn new(app_name: impl Into<String>, app_version: impl Into<String>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "system_time".into(),
                capability: "system.time".into(),
                description: "Get the current local date, time, weekday and UTC offset of the \
                              user's Mac, plus the HAMZA app name and version. When answering \
                              in Uzbek, use `weekdayUz` and `dateUz` exactly as given; do not \
                              translate the English weekday yourself."
                    .into(),
                input_schema: json!({"type": "object", "properties": {},
                                     "additionalProperties": false}),
                risk: RiskLevel::ReadOnly,
                timeout: Duration::from_secs(2),
                retry_safe: true,
                cancellable: true,
                heavy: false,
            },
            app_name: app_name.into(),
            app_version: app_version.into(),
        }
    }
}

#[async_trait]
impl Tool for SystemTimeTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn targets(&self, _input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(Vec::new())
    }

    fn preview(&self, _input: &Value) -> ToolPreview {
        ToolPreview {
            summary: "Read the current date and time (nothing is changed).".into(),
            details: Vec::new(),
            targets: Vec::new(),
        }
    }

    async fn execute(&self, _input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        if ctx.is_cancelled() {
            return Err(ToolError::Cancelled);
        }
        let now = Local::now();
        Ok(ToolOutput {
            content: json!({
                "local": now.to_rfc3339(),
                "date": now.format("%Y-%m-%d").to_string(),
                "time": now.format("%H:%M:%S").to_string(),
                "weekday": now.format("%A").to_string(),
                "weekdayUz": weekday_uz(now.date_naive()),
                "dateUz": date_uz(now.date_naive()),
                "isoWeekday": now.weekday().number_from_monday(),
                "utcOffset": now.offset().to_string(),
                "unix": now.timestamp(),
                "app": {"name": self.app_name, "version": self.app_version},
            }),
            origin: Origin::ToolTrusted,
            summary: format!("Local time {}", now.format("%Y-%m-%d %H:%M %:z")),
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        match output.content.get("unix").and_then(Value::as_i64) {
            Some(t) if t > 0 => Ok(()),
            _ => Err(ToolError::VerifyFailed("no timestamp in output".into())),
        }
    }
}

const WEEKDAYS_UZ: [&str; 7] = [
    "dushanba",
    "seshanba",
    "chorshanba",
    "payshanba",
    "juma",
    "shanba",
    "yakshanba",
];
const MONTHS_UZ: [&str; 12] = [
    "yanvar", "fevral", "mart", "aprel", "may", "iyun", "iyul", "avgust", "sentabr", "oktabr",
    "noyabr", "dekabr",
];

/// Uzbek (Latin) weekday name, computed, never left to the model (K20).
fn weekday_uz(d: NaiveDate) -> &'static str {
    WEEKDAYS_UZ[d.weekday().num_days_from_monday() as usize]
}

/// "2026-yil 8-dekabr, seshanba".
fn date_uz(d: NaiveDate) -> String {
    format!(
        "{}-yil {}-{}, {}",
        d.year(),
        d.day(),
        MONTHS_UZ[d.month0() as usize],
        weekday_uz(d)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::Authorized;
    use tokio_util::sync::CancellationToken;

    #[tokio::test]
    async fn returns_local_time_and_app_info() {
        let t = SystemTimeTool::new("HAMZA", "0.1.0");
        let ctx = ToolContext::new(
            Authorized::for_tests(),
            CancellationToken::new(),
            Vec::new(),
            "c".into(),
            None,
        );
        let out = t.execute(json!({}), &ctx).await.unwrap();
        assert_eq!(out.origin, Origin::ToolTrusted);
        assert_eq!(out.content["app"]["version"], "0.1.0");
        let offset = out.content["utcOffset"].as_str().unwrap();
        assert!(
            offset.starts_with('+') || offset.starts_with('-'),
            "{offset}"
        );
        t.verify(&json!({}), &out).unwrap();
        assert!(t.targets(&json!({})).unwrap().is_empty());
        assert!(WEEKDAYS_UZ.contains(&out.content["weekdayUz"].as_str().unwrap()));
    }

    #[test]
    fn uzbek_weekday_and_date_are_computed() {
        let tue = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        assert_eq!(weekday_uz(tue), "seshanba");
        assert_eq!(date_uz(tue), "2026-yil 8-dekabr, seshanba");
        let sun = NaiveDate::from_ymd_opt(2026, 1, 4).unwrap();
        assert_eq!(date_uz(sun), "2026-yil 4-yanvar, yakshanba");
    }
}
