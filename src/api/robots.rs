//! `/v2/robot-addresses` types: the addresses the monitoring robots reach
//! the monitored services from.

use serde::{Deserialize, Serialize};

/// `GET /v2/robot-addresses`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RobotAddresses {
    /// The team's announcement of a coming change, when there is one.
    pub notice: Option<String>,
    pub updated_at: Option<String>,
    /// What to allow today: every current address, the failover ones included.
    pub allow_now: Vec<String>,
    /// The current, planned and retired addresses.
    pub addresses: Vec<RobotAddress>,
}

/// One IPv4 or IPv6 address, or a CIDR block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RobotAddress {
    pub address: String,
    pub group: Option<String>,
    /// What reaches the service from this address, in the team's words.
    pub role: Option<String>,
    /// No robot leaves from it today: kept for a major outage, to allow all the same.
    pub failover: bool,
    /// The day a planned address starts, YYYY-MM-DD.
    pub from: Option<String>,
    /// The day a retired address ended, YYYY-MM-DD.
    pub until: Option<String>,
    pub note: Option<String>,
    /// `current`, `planned` or `retired`.
    pub status: String,
}
