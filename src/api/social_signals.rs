//! `/v2/social-signals` types: the published editions of the synthesis
//! written each week or month over the space's social monitoring.

use serde::{Deserialize, Serialize};

/// One row of `GET /v2/social-signals`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditionListItem {
    pub id: String,
    /// How often the synthesis is written: by week or by month.
    pub cadence: String,
    /// The period's key, such as an ISO week or a month.
    pub period: String,
    pub first_day: String,
    pub last_day: String,
    /// Grows when a revised edition of the same period is published again.
    pub version: i64,
    pub published_at: Option<String>,
}

/// The messages of one source (`twitter`, `totalBug`, `appStore`,
/// `googlePlay`) an edition read, and the ones it counted as signals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignalSource {
    pub source: String,
    pub read: i64,
    pub counted: i64,
}

/// `GET /v2/social-signals/{id}`: one published edition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edition {
    pub id: String,
    pub cadence: String,
    pub period: String,
    pub first_day: String,
    pub last_day: String,
    pub version: i64,
    pub published_at: Option<String>,
    pub title: String,
    pub subtitle: String,
    pub slides: i64,
    pub annex_sections: i64,
    pub messages_read: i64,
    pub messages_counted: i64,
    pub sources: Vec<SignalSource>,
    /// The deck as plain text, in the language it was written in (French).
    pub deck: String,
    /// The detailed annex as text, with `include=annex` only.
    pub annex: Option<String>,
}
