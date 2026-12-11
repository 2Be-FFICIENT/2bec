//! `/v2/runs` and `/v2/run-requests` types.
//!
//! Status and other codes are camelCase strings, never enums, and the API
//! writes `null` for every absent value, so nullable fields are `Option`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Run statuses the list filter accepts, as the API spells them.
pub const STATUSES: [&str; 5] = ["ok", "failed", "outOfScope", "neutralized", "notObserved"];

/// Named periods the list filter accepts.
pub const PERIODS: [&str; 9] = [
    "last24h",
    "last7d",
    "last30d",
    "today",
    "yesterday",
    "thisWeek",
    "lastWeek",
    "thisMonth",
    "lastMonth",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioRef {
    pub id: String,
    pub name: String,
    /// `transaction` or `socialMonitoring`.
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepRef {
    pub id: Option<String>,
    pub name: Option<String>,
    pub label: Option<String>,
    pub order: Option<i64>,
}

/// One row of `GET /v2/runs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunListItem {
    pub id: String,
    pub scenario: ScenarioRef,
    pub started_at: String,
    /// `ok`, `failed`, `outOfScope`, `neutralized`, `notObserved`.
    pub status: String,
    pub status_code: i64,
    pub performance: Option<String>,
    pub duration_ms: Option<i64>,
    pub failed_step: Option<StepRef>,
    pub replay: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    pub not_observed_reason: Option<String>,
    /// The run request the run came from; null for a scheduled run.
    #[serde(default)]
    pub request_id: Option<String>,
    /// The steps with their timings, when asked with `include=steps`.
    #[serde(default)]
    pub steps: Option<Vec<RunStep>>,
    /// The scenario's thresholds, when asked with `include=thresholds`.
    #[serde(default)]
    pub thresholds: Option<Thresholds>,
}

/// What `GET /v2/runs` adds to each row on request (`include=`).
pub const INCLUDES: [&str; 2] = ["steps", "thresholds"];

/// The three response time bounds, in milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Thresholds {
    pub target: serde_json::Number,
    pub client: serde_json::Number,
    pub unacceptable: serde_json::Number,
}

/// A custom indicator of a run: a value its script published under a name.
/// The value of a secret-named one is replaced by a mask and `masked` is true.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunValue {
    pub name: String,
    pub value: Option<String>,
    #[serde(default)]
    pub masked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStep {
    pub id: String,
    pub name: String,
    pub label: String,
    pub order: i64,
    pub measured: bool,
    pub duration_ms: Option<i64>,
    pub server_ms: Option<i64>,
    pub bytes: Option<i64>,
    pub performance: Option<String>,
    #[serde(default)]
    pub started_at: Option<String>,
    /// The step's own thresholds; null when none is set.
    #[serde(default)]
    pub thresholds: Option<Thresholds>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunFailure {
    pub failed_step: Option<StepRef>,
    pub failed_action: Option<String>,
    pub failed_action_id: Option<String>,
    pub failed_step_started_at: Option<String>,
    pub failed_step_duration_ms: Option<i64>,
    #[serde(default)]
    pub in_planned_interruption: bool,
    pub description: Option<String>,
    /// 0..=5.
    pub confidence: Option<i64>,
}

/// `GET /v2/runs/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub scenario: ScenarioRef,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub status: String,
    pub status_code: i64,
    pub performance: Option<String>,
    pub duration_ms: Option<i64>,
    pub replay: bool,
    #[serde(default)]
    pub voice_call: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    pub not_observed_reason: Option<String>,
    #[serde(default)]
    pub steps: Vec<RunStep>,
    pub failure: Option<RunFailure>,
    #[serde(default)]
    pub artifacts: Vec<String>,
    #[serde(default)]
    pub comment_count: i64,
    /// The run request the run came from; null for a scheduled run.
    #[serde(default)]
    pub request_id: Option<String>,
    /// The scenario's thresholds; null when none is set.
    #[serde(default)]
    pub thresholds: Option<Thresholds>,
    /// What the script published while it ran, in the order published.
    #[serde(default, deserialize_with = "super::null_as_default")]
    pub values: Vec<RunValue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunComment {
    pub id: String,
    pub author: String,
    pub at: String,
    pub text: String,
}

/// Body of `POST /v2/runs:comment`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkCommentWrite<'a> {
    pub runs: &'a [String],
    pub text: &'a str,
}

/// The comment a bulk write left on one run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunCommentRef {
    pub run: String,
    pub comment: RunComment,
}

/// A run a bulk write could not touch, and why (`notOwned`, `unavailable`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRefusal {
    pub run: String,
    pub reason: String,
}

/// Answer of `POST /v2/runs:comment`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkCommentResult {
    pub commented: i64,
    #[serde(default)]
    pub comments: Vec<RunCommentRef>,
    #[serde(default)]
    pub failed: Vec<RunRefusal>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunVerdict {
    pub failed_step: Option<String>,
    pub failed_action: Option<String>,
    pub error_message: Option<String>,
    pub pattern_search: Option<String>,
    #[serde(default)]
    pub expected_pattern_count: i64,
    #[serde(default)]
    pub text_not_found: Vec<String>,
    #[serde(default)]
    pub web_service_errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JourneyStep {
    pub name: String,
    pub label: String,
    pub order: i64,
    pub state: String,
    pub offset_ms: Option<i64>,
    pub duration_ms: Option<i64>,
    pub measured: bool,
    pub action_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Opale {
    pub description: String,
    pub confidence: i64,
    pub confidence_reason: Option<String>,
    #[serde(default)]
    pub possible_causes: Vec<String>,
    #[serde(default)]
    pub tips: Vec<String>,
    pub model: Option<String>,
    #[serde(default)]
    pub recycled: bool,
}

/// `GET /v2/runs/{id}/diagnosis`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnosis {
    pub id: String,
    pub scenario: ScenarioRef,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub status: String,
    #[serde(default)]
    pub failure: RunFailure,
    #[serde(default)]
    pub verdict: RunVerdict,
    #[serde(default)]
    pub journey: Vec<JourneyStep>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub comments: Vec<RunComment>,
    pub opale: Option<Opale>,
    #[serde(default)]
    pub opale_available: bool,
    /// What the script published during the run, as on the run itself.
    #[serde(default, deserialize_with = "super::null_as_default")]
    pub values: Vec<RunValue>,
}

/// One entry of `GET /v2/runs/{id}/artifacts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    /// `video`, `screenshot`, `fluxzy`, `har`, `pcap` or `wav`.
    pub kind: String,
    pub content_type: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunTag {
    pub id: String,
    pub name: String,
}

/// Answer of the tag and untag routes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunTags {
    pub run: String,
    pub scenario: ScenarioRef,
    #[serde(default)]
    pub tags: Vec<RunTag>,
}

/// The run a finished request produced, to read with `GET /v2/runs/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestRun {
    pub id: String,
    /// `succeeded`, `failed` or `notObserved`.
    pub outcome: String,
    pub duration_ms: Option<i64>,
}

/// A run request (immediate run) as listed, created or polled, with the life
/// of its run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRequest {
    pub id: String,
    pub scenario: ScenarioRef,
    pub requested_at: String,
    pub requested_by: Option<String>,
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    pub comment: Option<String>,
    /// `accepted`, `refused`, `failed` or `withdrawn`.
    pub outcome: String,
    pub error: Option<String>,
    /// `sleeping`, `alreadyRunning`, `waitingForTarget`, `running`,
    /// `forbiddenView`, `done`, `unknown` or null.
    pub stage: Option<String>,
    #[serde(default)]
    pub stage_at: Option<String>,
    /// Why the run waits: `scheduledRunInProgress`, `calendarClosed`,
    /// `halted`, `systemFailDelay`, `noFreeRobot` or `preparing`.
    #[serde(default)]
    pub queue_reason: Option<String>,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub ended_at: Option<String>,
    #[serde(default)]
    pub expected_end_at: Option<String>,
    /// True once nothing more will change.
    #[serde(default)]
    pub terminal: bool,
    /// `succeeded`, `failed`, `notObserved` or `lost`; null while open.
    #[serde(default)]
    pub run_outcome: Option<String>,
    #[serde(default)]
    pub run: Option<RequestRun>,
    #[serde(default)]
    pub withdrawn_at: Option<String>,
    #[serde(default)]
    pub withdrawn_by: Option<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestVariable {
    pub name: String,
    pub default_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestQuota {
    pub limit: i64,
    pub window_minutes: i64,
    pub min_interval_minutes: i64,
    pub used_in_window: i64,
    pub remaining: i64,
    pub allowed: bool,
    pub next_allowed_at: Option<String>,
}

/// `GET /v2/scenarios/{id}/run-requests`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRequestState {
    pub scenario: ScenarioRef,
    pub active: bool,
    pub job_active: bool,
    pub schedulable: bool,
    pub not_schedulable_reason: Option<String>,
    pub paused: bool,
    pub paused_since: Option<String>,
    pub in_off_period: bool,
    pub off_period_end: Option<String>,
    #[serde(default)]
    pub variables: Vec<RequestVariable>,
    pub quota: RequestQuota,
    /// Median duration of the last successful runs; null when there is none.
    #[serde(default)]
    pub typical_duration_ms: Option<i64>,
    /// The requests still open (one at most), oldest first.
    #[serde(default)]
    pub open: Vec<RunRequest>,
    #[serde(default)]
    pub recent: Vec<RunRequest>,
}

/// Body of `POST /v2/scenarios/{id}/run-requests`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRequestWrite {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_item_with_nulls_parses() {
        let json = r#"{"id":"r1","scenario":{"id":"s1","name":"Login","kind":"transaction"},
            "startedAt":"2026-10-11T08:00:00+02:00","status":"failed","statusCode":100,
            "performance":null,"durationMs":1234,
            "failedStep":{"id":"st1","name":"login","label":"Login","order":2},
            "replay":false,"tags":["prod"],"notObservedReason":null}"#;
        let r: RunListItem = serde_json::from_str(json).unwrap();
        assert_eq!(r.status, "failed");
        assert_eq!(r.failed_step.unwrap().label.as_deref(), Some("Login"));
        assert_eq!(r.performance, None);
    }

    #[test]
    fn list_item_keeps_the_included_steps_and_thresholds() {
        let json = r#"{"id":"r1","scenario":{"id":"s1","name":"Login","kind":"transaction"},
            "startedAt":"2026-10-11T08:00:00+02:00","status":"ok","statusCode":0,
            "performance":"target","durationMs":1234,"failedStep":null,
            "replay":false,"tags":[],"notObservedReason":null,"requestId":null,
            "steps":[{"id":"st1","name":"home","label":"Home","order":1,"measured":true,
                      "durationMs":5,"serverMs":2,"bytes":100,"performance":"target",
                      "startedAt":"2026-10-11T08:00:01+02:00",
                      "thresholds":{"target":1000.0,"client":2000.0,"unacceptable":4000.0}}],
            "thresholds":{"target":2000.0,"client":4000.0,"unacceptable":8000.0}}"#;
        let r: RunListItem = serde_json::from_str(json).unwrap();
        assert_eq!(r.steps.as_ref().unwrap().len(), 1);
        let back = serde_json::to_value(&r).unwrap();
        assert_eq!(
            back,
            serde_json::from_str::<serde_json::Value>(json).unwrap()
        );
    }

    #[test]
    fn run_detail_parses() {
        let json = r#"{"id":"r1","scenario":{"id":"s1","name":"Login","kind":"transaction"},
            "startedAt":"2026-10-11T08:00:00+02:00","endedAt":null,"status":"ok","statusCode":0,
            "performance":"target","durationMs":10,"replay":false,"voiceCall":false,"tags":[],
            "notObservedReason":null,
            "steps":[{"id":"st1","name":"home","label":"Home","order":1,"measured":true,
                      "durationMs":5,"serverMs":2,"bytes":100,"performance":"target"}],
            "failure":null,"artifacts":["video"],"commentCount":0}"#;
        let r: Run = serde_json::from_str(json).unwrap();
        assert_eq!(r.steps.len(), 1);
        assert!(r.failure.is_none());
        assert_eq!(r.artifacts, ["video"]);
    }

    #[test]
    fn run_detail_keeps_thresholds_step_starts_and_values() {
        let json = r#"{"id":"r1","scenario":{"id":"s1","name":"Login","kind":"transaction"},
            "startedAt":"2026-10-11T08:00:00+02:00","endedAt":null,"status":"ok","statusCode":0,
            "performance":"target","durationMs":10,"replay":false,"voiceCall":false,"tags":[],
            "notObservedReason":null,
            "steps":[{"id":"st1","name":"home","label":"Home","order":1,"measured":true,
                      "durationMs":5,"serverMs":2,"bytes":100,"performance":"target",
                      "startedAt":"2026-10-11T08:00:01+02:00",
                      "thresholds":{"target":1000.0,"client":2500.5,"unacceptable":5000.0}}],
            "failure":null,"artifacts":[],"commentCount":0,"requestId":null,
            "thresholds":{"target":2000.0,"client":4000.0,"unacceptable":8000.0},
            "values":[{"name":"orderId","value":"A-42","masked":false},
                      {"name":"password","value":"***","masked":true}]}"#;
        let r: Run = serde_json::from_str(json).unwrap();
        assert_eq!(r.values.len(), 2);
        assert!(r.values[1].masked);
        assert_eq!(r.thresholds.as_ref().unwrap().client.as_f64(), Some(4000.0));
        let back = serde_json::to_value(&r).unwrap();
        assert_eq!(
            back,
            serde_json::from_str::<serde_json::Value>(json).unwrap()
        );
    }

    #[test]
    fn null_values_read_as_none_published() {
        let json = r#"{"id":"r1","scenario":{"id":"s1","name":"Login","kind":"transaction"},
            "startedAt":"2026-10-11T08:00:00+02:00","endedAt":null,"status":"ok","statusCode":0,
            "performance":null,"durationMs":10,"replay":false,"notObservedReason":null,
            "failure":null,"thresholds":null,"values":null}"#;
        let r: Run = serde_json::from_str(json).unwrap();
        assert!(r.values.is_empty());
        assert_eq!(r.thresholds, None);
    }

    #[test]
    fn run_request_carries_the_life_of_its_run() {
        let json = r#"{"id":"q1","scenario":{"id":"s1","name":"Login","kind":"transaction"},
            "requestedAt":"2026-10-11T08:00:00Z","requestedBy":"ci","variables":{},"comment":null,
            "outcome":"accepted","error":null,"stage":"done","stageAt":"2026-10-11T08:01:00Z",
            "queueReason":null,"startedAt":"2026-10-11T08:00:30Z","endedAt":"2026-10-11T08:01:00Z",
            "expectedEndAt":null,"terminal":true,"runOutcome":"succeeded",
            "run":{"id":"r1","outcome":"succeeded","durationMs":30000},
            "withdrawnAt":null,"withdrawnBy":null,"warnings":[]}"#;
        let r: RunRequest = serde_json::from_str(json).unwrap();
        assert!(r.terminal);
        assert_eq!(r.run_outcome.as_deref(), Some("succeeded"));
        assert_eq!(r.run.as_ref().unwrap().duration_ms, Some(30000));
        let back: serde_json::Value = serde_json::to_value(&r).unwrap();
        assert_eq!(
            back,
            serde_json::from_str::<serde_json::Value>(json).unwrap()
        );
    }

    #[test]
    fn run_request_without_the_lifecycle_fields_still_parses() {
        let json = r#"{"id":"q1","scenario":{"id":"s1","name":"Login","kind":"transaction"},
            "requestedAt":"2026-10-11T08:00:00Z","requestedBy":null,"comment":null,
            "outcome":"accepted","error":null,"stage":"sleeping"}"#;
        let r: RunRequest = serde_json::from_str(json).unwrap();
        assert!(!r.terminal);
        assert_eq!(r.run, None);
        assert_eq!(r.queue_reason, None);
    }

    #[test]
    fn run_request_write_omits_empty_fields() {
        let w = RunRequestWrite::default();
        assert_eq!(serde_json::to_string(&w).unwrap(), "{}");
        let mut w = RunRequestWrite::default();
        w.variables.insert("USER".into(), "bob".into());
        w.comment = Some("smoke".into());
        assert_eq!(
            serde_json::to_string(&w).unwrap(),
            r#"{"variables":{"USER":"bob"},"comment":"smoke"}"#
        );
    }
}
