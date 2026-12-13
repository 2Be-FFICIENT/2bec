//! `/v2/data-exports` types: the files of monitoring results a script
//! writes on a schedule and mails, their runs and the file of each run.

use serde::{Deserialize, Serialize};

/// The period a run covered: half-open instants and its label (the day, the
/// ISO week such as `2026-W38`, or the month).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPeriod {
    pub from: String,
    pub to: String,
    pub label: String,
}

/// The last run of an export, on the export itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastRun {
    pub id: String,
    pub period: ExportPeriod,
    /// `succeeded`, `failed` or `stopped`.
    pub status: String,
    pub error: Option<String>,
    pub started_at: String,
    pub duration_ms: i64,
    pub lines: i64,
    pub bytes: i64,
    /// `sent`, `failed` or `none`.
    pub delivery: String,
    pub delivery_error: Option<String>,
}

/// One row of `GET /v2/data-exports`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataExport {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// `daily`, `weekly` or `monthly`.
    pub cadence: String,
    pub recipients: Vec<String>,
    pub language: String,
    pub active: bool,
    /// `active`, `off` (switched off by a person) or `disabled` (by the platform).
    pub state: String,
    /// `failing`, `key-revoked` or `key-expired`, when disabled.
    pub disabled_reason: Option<String>,
    pub disabled_at: Option<String>,
    /// The API key the script reads with.
    pub key_name: String,
    pub last_run: Option<LastRun>,
    pub created_at: String,
    pub updated_at: Option<String>,
}

/// `GET /v2/data-exports/{id}`: the export with its script, its parameters
/// and the template it started from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataExportDetail {
    #[serde(flatten)]
    pub export: DataExport,
    /// JavaScript.
    pub script: String,
    /// A JSON object as text; null when the export has none.
    pub parameters: Option<String>,
    /// The template the export started from, when it did.
    pub template: Option<String>,
}

/// One run of an export; `log` on the single read only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRun {
    pub id: String,
    pub export: String,
    /// `schedule` or `resend`.
    pub trigger: String,
    pub period: ExportPeriod,
    /// `succeeded`, `failed` (the script threw or wrote nothing) or `stopped`
    /// (a limit: time, memory, calls, size).
    pub status: String,
    pub error: Option<String>,
    pub started_at: String,
    pub ended_at: String,
    pub duration_ms: i64,
    pub api_calls: i64,
    pub lines: i64,
    pub bytes: i64,
    pub file_name: Option<String>,
    /// While the file is kept (30 days).
    pub has_file: bool,
    /// `sent`, `failed` or `none` (no file to send).
    pub delivery: String,
    pub delivery_error: Option<String>,
    pub recipients: Vec<String>,
    pub log: Option<String>,
}

/// The name to save a run's file under, from the name the API gives: its
/// last path component only, so a name can never leave the current folder.
pub fn safe_file_name(name: &str) -> Option<String> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("").trim();
    if base.is_empty() || base == "." || base == ".." || base.contains('\0') {
        return None;
    }
    Some(base.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_never_leave_the_folder() {
        assert_eq!(
            safe_file_name("runs-2026-W41.csv").as_deref(),
            Some("runs-2026-W41.csv")
        );
        assert_eq!(
            safe_file_name("../../etc/passwd").as_deref(),
            Some("passwd")
        );
        assert_eq!(
            safe_file_name("C:\\Users\\x\\out.csv").as_deref(),
            Some("out.csv")
        );
        assert_eq!(safe_file_name("/abs/out.csv").as_deref(), Some("out.csv"));
        assert_eq!(safe_file_name(".."), None);
        assert_eq!(safe_file_name("dir/"), None);
        assert_eq!(safe_file_name(""), None);
    }

    #[test]
    fn a_row_and_its_detail_round_trip() {
        let json = serde_json::json!({
            "id": "e1", "name": "Weekly runs", "description": null, "cadence": "weekly",
            "recipients": ["ops@example.com"], "language": "en", "active": true, "state": "active",
            "disabledReason": null, "disabledAt": null, "keyName": "exports", "lastRun": null,
            "createdAt": "2026-01-01T00:00:00+00:00", "updatedAt": null
        });
        let e: DataExport = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(&e).unwrap(), json);

        let mut detail = json;
        detail["script"] = "write('a')".into();
        detail["parameters"] = serde_json::Value::Null;
        detail["template"] = "runs".into();
        let d: DataExportDetail = serde_json::from_value(detail.clone()).unwrap();
        assert_eq!(d.export.name, "Weekly runs");
        assert_eq!(serde_json::to_value(&d).unwrap(), detail);
    }
}
