//! End-to-end tests of `2bec robot-addresses` against a mock API. No network.

use crate::common::IsolatedEnv;
use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "2bef_live_abcdefghijklmnopqrstuvwxyz012345";

fn addresses() -> serde_json::Value {
    serde_json::json!({
        "notice": "A new range starts on 2027-01-15.",
        "updatedAt": "2026-12-01T10:00:00+01:00",
        "allowNow": ["203.0.113.0/28", "2001:db8::/48", "198.51.100.7"],
        "addresses": [
            {"address": "203.0.113.0/28", "group": "Paris", "role": "Web robots", "failover": false,
             "from": null, "until": null, "note": null, "status": "current"},
            {"address": "198.51.100.7", "group": "Paris", "role": null, "failover": true,
             "from": null, "until": null, "note": "major outage only", "status": "current"},
            {"address": "192.0.2.64/27", "group": null, "role": "Web robots", "failover": false,
             "from": "2027-01-15", "until": null, "note": null, "status": "planned"},
            {"address": "192.0.2.9", "group": null, "role": null, "failover": false,
             "from": null, "until": "2026-06-30", "note": null, "status": "retired"}
        ]
    })
}

fn cmd(server: &MockServer, dir: &TempDir) -> Command {
    let mut c = Command::cargo_bin("2bec").unwrap();
    c.isolate_env()
        .env("TWOBEC_CONFIG_DIR", dir.path())
        .env("TWOBEC_API_URL", server.uri())
        .env("TWOBEC_TOKEN", KEY);
    c
}

#[tokio::test(flavor = "multi_thread")]
async fn lists_every_address_with_its_status() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/robot-addresses"))
        .respond_with(ResponseTemplate::new(200).set_body_json(addresses()))
        .expect(2)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .arg("robot-addresses")
        .assert()
        .success()
        .stdout(predicate::str::starts_with(
            "ADDRESS\tSTATUS\tFAILOVER\tFROM\tUNTIL\tGROUP\tROLE\tNOTE\n",
        ))
        .stdout(predicate::str::contains(
            "203.0.113.0/28\tcurrent\t\t-\t-\tParis\tWeb robots\t-\n",
        ))
        .stdout(predicate::str::contains(
            "198.51.100.7\tcurrent\tyes\t-\t-\tParis\t-\tmajor outage only\n",
        ))
        .stdout(predicate::str::contains(
            "192.0.2.64/27\tplanned\t\t2027-01-15\t-\t-\tWeb robots\t-\n",
        ))
        .stdout(predicate::str::contains(
            "192.0.2.9\tretired\t\t-\t2026-06-30\t-\t-\t-\n",
        ))
        .stderr(predicate::str::contains(
            "Notice: A new range starts on 2027-01-15.",
        ));

    let out = cmd(&server, &dir)
        .args(["robot-addresses", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out).unwrap(),
        addresses()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn allow_now_prints_one_address_per_line_and_nothing_else() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/robot-addresses"))
        .respond_with(ResponseTemplate::new(200).set_body_json(addresses()))
        .expect(1)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["robot-addresses", "--allow-now"])
        .assert()
        .success()
        .stdout("203.0.113.0/28\n2001:db8::/48\n198.51.100.7\n")
        .stderr("");
    cmd(&server, &dir)
        .args(["robot-addresses", "--allow-now", "--json"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("cannot be used with"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_scope_names_scenarios_read() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/robot-addresses"))
        .respond_with(
            ResponseTemplate::new(403)
                .insert_header("content-type", "application/problem+json")
                .set_body_json(serde_json::json!({
                    "type": "urn:pegas:problem:scope-missing", "title": "T", "status": 403,
                    "detail": "D"
                })),
        )
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .arg("robot-addresses")
        .assert()
        .code(3)
        .stderr(predicate::str::contains("scenarios:read"));
}
