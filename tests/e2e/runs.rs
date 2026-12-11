//! End-to-end tests of `2bec runs` against a mock API. No network.

use crate::common::IsolatedEnv;
use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;
use wiremock::matchers::{body_json, header, header_exists, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "2bef_live_abcdefghijklmnopqrstuvwxyz012345";
const RUN: &str = "11111111-1111-4111-8111-111111111111";
const RUN2: &str = "22222222-2222-4222-8222-222222222222";
const SCENARIO: &str = "33333333-3333-4333-8333-333333333333";
const COMMENT: &str = "44444444-4444-4444-8444-444444444444";
const REQUEST: &str = "55555555-5555-4555-8555-555555555555";

fn scenario() -> serde_json::Value {
    serde_json::json!({"id": SCENARIO, "name": "Login", "kind": "transaction"})
}

fn run_item(id: &str, status: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id, "scenario": scenario(), "startedAt": "2026-10-11T08:00:00+02:00",
        "status": status, "statusCode": if status == "ok" {0} else {100},
        "performance": "target", "durationMs": 1500,
        "failedStep": if status == "ok" { serde_json::Value::Null } else {
            serde_json::json!({"id": null, "name": "login", "label": "Login", "order": 2}) },
        "replay": false, "tags": ["prod"], "notObservedReason": null
    })
}

fn problem(code: &str, status: u16) -> ResponseTemplate {
    ResponseTemplate::new(status)
        .insert_header("content-type", "application/problem+json")
        .set_body_json(serde_json::json!({
            "type": format!("urn:pegas:problem:{code}"), "title": "T", "status": status,
            "detail": "D", "instance": "/v2/runs", "traceId": "trace123"
        }))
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
async fn list_sends_filters_and_prints_tsv_in_a_pipe() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/runs"))
        .and(query_param("status", "failed"))
        .and(query_param("period", "today"))
        .and(query_param("limit", "50"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "items": [run_item(RUN, "failed")], "next": null, "total": 1
        })))
        .expect(1)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "list", "--status", "FAILED", "--period", "today"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with(
            "ID\tSTARTED\tSCENARIO\tSTATUS\tDURATION\tFAILED STEP\tTAGS\n",
        ))
        .stdout(predicate::str::contains(format!(
            "{RUN}\t2026-10-11 08:00\tLogin\tfailed\t1.5s\tLogin\tprod\n"
        )));
}

#[tokio::test(flavor = "multi_thread")]
async fn list_include_asks_for_steps_and_thresholds_and_keeps_them_in_json() {
    let server = MockServer::start().await;
    let mut item = run_item(RUN, "ok");
    item["steps"] = serde_json::json!([{"id": "s1", "name": "home", "label": "Home", "order": 1,
        "measured": true, "durationMs": 700, "serverMs": 100, "bytes": 2048, "performance": "target",
        "startedAt": "2026-10-11T08:00:01+02:00",
        "thresholds": {"target": 1000, "client": 2000, "unacceptable": 4000}}]);
    item["thresholds"] = serde_json::json!({"target": 2000, "client": 4000, "unacceptable": 8000});
    Mock::given(method("GET"))
        .and(path("/v2/runs"))
        .and(query_param("include", "steps"))
        .and(query_param("include", "thresholds"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "items": [item], "next": null, "total": 1
        })))
        .expect(2)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    for include in [
        vec!["--include", "steps,Thresholds"],
        vec!["--include", "steps", "--include", "thresholds"],
    ] {
        cmd(&server, &dir)
            .args(["runs", "list"])
            .args(include)
            .args([
                "--jq",
                ".[0] | [.steps[0].startedAt, .steps[0].thresholds.client, .thresholds.target]",
            ])
            .assert()
            .success()
            .stdout(predicate::function(|s: &str| {
                s.split_whitespace().collect::<String>()
                    == r#"["2026-10-11T08:00:01+02:00",2000,2000]"#
            }));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn list_include_is_checked_locally() {
    let server = MockServer::start().await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "list", "--include", "video", "--json"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "--include `video` is not one of steps, thresholds",
        ));
    cmd(&server, &dir)
        .args(["runs", "list", "--include", "steps"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("use it with --json or --jq"));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn list_all_follows_cursors() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/runs"))
        .and(query_param("limit", "200"))
        .and(query_param("cursor", "MjAw"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "items": [run_item(RUN2, "ok")], "next": null, "total": 2
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/runs"))
        .and(query_param("limit", "200"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "items": [run_item(RUN, "failed")], "next": "MjAw", "total": 2
        })))
        .expect(1)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    let out = cmd(&server, &dir)
        .args(["runs", "list", "--all", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    let ids: Vec<&str> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [RUN, RUN2]);
}

#[tokio::test(flavor = "multi_thread")]
async fn list_rejects_bad_filters_locally() {
    let server = MockServer::start().await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "list", "--status", "broken"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("--status `broken` is not one of"));
    cmd(&server, &dir)
        .args(["runs", "get", "not-a-guid"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("must be a GUID"));
    assert_eq!(server.received_requests().await.unwrap().len(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn get_prints_the_run_and_maps_not_found() {
    let server = MockServer::start().await;
    let mut run = run_item(RUN, "failed");
    run["endedAt"] = "2026-10-11T08:00:02+02:00".into();
    run["voiceCall"] = false.into();
    run["steps"] = serde_json::json!([{"id": "s1", "name": "home", "label": "Home", "order": 1,
        "measured": true, "durationMs": 700, "serverMs": 100, "bytes": 2048, "performance": "target"}]);
    run["failure"] = serde_json::json!({"failedStep": {"id": null, "name": "login", "label": "Login", "order": 2},
        "failedAction": "click", "failedActionId": null, "failedStepStartedAt": null,
        "failedStepDurationMs": null, "inPlannedInterruption": false, "description": "Button missing", "confidence": 4});
    run["artifacts"] = serde_json::json!(["video", "screenshot"]);
    run["commentCount"] = 1.into();
    Mock::given(method("GET"))
        .and(path(format!("/v2/runs/{RUN}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(run))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/runs/{RUN2}")))
        .respond_with(problem("not-found", 404))
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "get", RUN])
        .assert()
        .success()
        .stdout(predicate::str::contains("Status:      failed"))
        .stdout(predicate::str::contains("Description: Button missing"))
        .stdout(predicate::str::contains("Artifacts:   video, screenshot"))
        .stdout(predicate::str::contains(
            "1\tHome\t700ms\t100ms\t2048\ttarget",
        ));
    cmd(&server, &dir)
        .args(["runs", "get", RUN2])
        .assert()
        .code(5)
        .stderr(predicate::str::contains("(not-found)"));
}

#[tokio::test(flavor = "multi_thread")]
async fn get_shows_thresholds_step_starts_and_published_values() {
    let server = MockServer::start().await;
    let mut run = run_item(RUN, "ok");
    run["endedAt"] = "2026-10-11T08:00:02+02:00".into();
    run["steps"] = serde_json::json!([{"id": "s1", "name": "home", "label": "Home", "order": 1,
        "measured": true, "durationMs": 700, "serverMs": 100, "bytes": 2048, "performance": "target",
        "startedAt": "2026-10-11T08:00:01+02:00",
        "thresholds": {"target": 1000.0, "client": 2000.0, "unacceptable": 4000.0}}]);
    run["failure"] = serde_json::Value::Null;
    run["artifacts"] = serde_json::json!([]);
    run["commentCount"] = 0.into();
    run["thresholds"] =
        serde_json::json!({"target": 2000.0, "client": 4000.0, "unacceptable": 8500.0});
    run["values"] = serde_json::json!([
        {"name": "orderId", "value": "A-42", "masked": false},
        {"name": "password", "value": "***", "masked": true}]);
    Mock::given(method("GET"))
        .and(path(format!("/v2/runs/{RUN}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(run))
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "get", RUN])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Thresholds:  target 2.0s, client 4.0s, unacceptable 8.5s",
        ))
        .stdout(predicate::str::contains(
            "1\tHome\t700ms\t100ms\t2048\ttarget\t2026-10-11 08:00",
        ))
        .stdout(predicate::str::contains("orderId\tA-42"))
        .stdout(predicate::str::contains("password\t***"));

    cmd(&server, &dir)
        .args([
            "runs",
            "get",
            RUN,
            "--jq",
            "[.values[1].masked, .steps[0].thresholds.client, .thresholds.unacceptable]",
        ])
        .assert()
        .success()
        .stdout(predicate::function(|s: &str| {
            s.split_whitespace().collect::<String>() == "[true,2000.0,8500.0]"
                || s.split_whitespace().collect::<String>() == "[true,2000,8500]"
        }));
}

#[tokio::test(flavor = "multi_thread")]
async fn diagnosis_shows_the_published_values() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/runs/{RUN}/diagnosis")))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": RUN, "scenario": scenario(), "startedAt": "2026-10-11T08:00:00+02:00",
            "endedAt": null, "status": "failed",
            "failure": {"failedStep": null, "failedAction": null, "failedActionId": null,
                "failedStepStartedAt": null, "failedStepDurationMs": null,
                "inPlannedInterruption": false, "description": null, "confidence": null},
            "verdict": {"failedStep": null, "failedAction": null, "errorMessage": null,
                "patternSearch": null, "expectedPatternCount": 0, "textNotFound": [],
                "webServiceErrors": []},
            "journey": [], "tags": [], "comments": [], "opale": null, "opaleAvailable": false,
            "values": [{"name": "orderId", "value": "A-42", "masked": false}]
        })))
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "diagnosis", RUN])
        .assert()
        .success()
        .stdout(predicate::str::contains("orderId\tA-42"));

    cmd(&server, &dir)
        .args(["runs", "diagnosis", RUN, "--jq", ".values[0].name"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"orderId\""));
}

#[tokio::test(flavor = "multi_thread")]
async fn comments_add_many_posts_once_and_reports_the_refused_runs() {
    let server = MockServer::start().await;
    let result = serde_json::json!({
        "commented": 1,
        "comments": [{"run": RUN, "comment": {"id": COMMENT, "author": "ci",
            "at": "2026-10-11T09:00:00+02:00", "text": "CDN outage"}}],
        "failed": [{"run": RUN2, "reason": "notOwned"}]
    });
    Mock::given(method("POST"))
        .and(path("/v2/runs:comment"))
        .and(header_exists("Idempotency-Key"))
        .and(body_json(
            serde_json::json!({"runs": [RUN, RUN2], "text": "CDN outage"}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(result.clone()))
        .expect(2)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    // A run given twice is sent once.
    cmd(&server, &dir)
        .args(["runs", "comments", "add-many", "CDN outage", RUN, RUN2, RUN])
        .assert()
        .success()
        .stdout(predicate::str::contains("Commented 1 of 2 runs"))
        .stderr(predicate::str::contains(format!(
            "warning: run {RUN2} was not commented (notOwned)"
        )));

    let out = cmd(&server, &dir)
        .args([
            "runs",
            "comments",
            "add-many",
            "CDN outage",
            RUN,
            RUN2,
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out).unwrap(),
        result
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn comments_add_many_fails_when_no_run_was_commented() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v2/runs:comment"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "commented": 0, "comments": [], "failed": [{"run": RUN, "reason": "notOwned"}]
        })))
        .expect(1)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "comments", "add-many", "CDN outage", RUN])
        .assert()
        .failure()
        .stdout(predicate::str::contains("Commented 0 of 1 runs"))
        .stderr(predicate::str::contains("(notOwned)"))
        .stderr(predicate::str::contains("no run was commented"));
}

#[tokio::test(flavor = "multi_thread")]
async fn comments_add_many_checks_its_arguments_locally() {
    let server = MockServer::start().await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "comments", "add-many", "text", "nope"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("run id"));
    cmd(&server, &dir)
        .args(["runs", "comments", "add-many", "", RUN])
        .assert()
        .failure()
        .stderr(predicate::str::contains("the comment text is empty"));
    let many: Vec<String> = (0..201)
        .map(|i| format!("11111111-1111-4111-8111-{i:012}"))
        .collect();
    cmd(&server, &dir)
        .args(["runs", "comments", "add-many", "text"])
        .args(&many)
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "201 runs given; the limit is 200 per call",
        ));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn scope_missing_is_an_auth_failure() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/runs"))
        .respond_with(problem("scope-missing", 403))
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "list"])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("lacks the scope"));
}

#[tokio::test(flavor = "multi_thread")]
async fn download_writes_the_file_atomically() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/runs/{RUN}/artifacts/screenshot")))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "image/png")
                .set_body_bytes(b"PNGDATA".to_vec()),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/runs/{RUN}/artifacts/wav")))
        .respond_with(problem("no-artifact", 404))
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();
    let target = dir.path().join("shot.png");

    cmd(&server, &dir)
        .args(["runs", "download", RUN, "screenshot", "-o"])
        .arg(&target)
        .assert()
        .success()
        .stderr(predicate::str::contains("(7 bytes)"));
    assert_eq!(std::fs::read(&target).unwrap(), b"PNGDATA");

    let missing = dir.path().join("audio.wav");
    cmd(&server, &dir)
        .args(["runs", "download", RUN, "wav", "-o"])
        .arg(&missing)
        .assert()
        .code(5);
    assert!(!missing.exists());
    assert!(!dir.path().join("audio.wav.part").exists());

    cmd(&server, &dir)
        .args(["runs", "download", RUN, "screenshot", "-o", "-"])
        .assert()
        .success()
        .stdout("PNGDATA");
}

#[tokio::test(flavor = "multi_thread")]
async fn download_knows_the_capture_kinds() {
    let server = MockServer::start().await;
    for (kind, content_type) in [
        ("fluxzy", "application/zip"),
        ("har", "application/json"),
        ("pcap", "application/x-pcapng"),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("/v2/runs/{RUN}/artifacts/{kind}")))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("content-type", content_type)
                    .set_body_bytes(kind.as_bytes().to_vec()),
            )
            .mount(&server)
            .await;
    }
    let dir = TempDir::new().unwrap();

    for (kind, file) in [
        ("fluxzy", format!("{RUN}.fxzy")),
        ("har", format!("{RUN}.har")),
        ("pcap", format!("{RUN}.pcapng")),
    ] {
        cmd(&server, &dir)
            .current_dir(dir.path())
            .args(["runs", "download", RUN, kind])
            .assert()
            .success()
            .stderr(predicate::str::contains(&file));
        assert_eq!(
            std::fs::read(dir.path().join(&file)).unwrap(),
            kind.as_bytes()
        );
    }

    cmd(&server, &dir)
        .args(["runs", "download", RUN, "fiddler"])
        .assert()
        .code(2);
}

#[tokio::test(flavor = "multi_thread")]
async fn comment_add_is_idempotent_and_edit_sends_if_match() {
    let server = MockServer::start().await;
    let comment = serde_json::json!({"id": COMMENT, "author": "ci", "at": "2026-10-11T09:00:00+02:00", "text": "hello"});
    Mock::given(method("POST"))
        .and(path(format!("/v2/runs/{RUN}/comments")))
        .and(header_exists("Idempotency-Key"))
        .and(body_json(serde_json::json!({"text": "hello"})))
        .respond_with(
            ResponseTemplate::new(201)
                .insert_header("ETag", "W/\"abc\"")
                .set_body_json(comment.clone()),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PATCH"))
        .and(path(format!("/v2/runs/{RUN}/comments/{COMMENT}")))
        .and(header("If-Match", "W/\"abc\""))
        .and(header("content-type", "application/merge-patch+json"))
        .and(body_json(serde_json::json!({"text": "edited"})))
        .respond_with(ResponseTemplate::new(200).insert_header("ETag", "W/\"def\"").set_body_json(
            serde_json::json!({"id": COMMENT, "author": "ci", "at": "2026-10-11T09:00:00+02:00", "text": "edited"}),
        ))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path(format!("/v2/runs/{RUN}/comments/{COMMENT}")))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    let out = cmd(&server, &dir)
        .args(["runs", "comments", "add", RUN, "-", "--json"])
        .write_stdin("hello\n")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(v["etag"], "W/\"abc\"");

    cmd(&server, &dir)
        .args([
            "runs",
            "comments",
            "edit",
            RUN,
            COMMENT,
            "edited",
            "--if-match",
            "W/\"abc\"",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("ETag:    W/\"def\""));

    cmd(&server, &dir)
        .args(["runs", "comments", "rm", RUN, COMMENT])
        .assert()
        .success()
        .stderr(predicate::str::contains("Deleted comment"));

    cmd(&server, &dir)
        .args(["runs", "comments", "add", RUN, ""])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("empty"));
}

/// A run request at a point of its life: queued, running, or over with its run.
fn request(stage: &str) -> serde_json::Value {
    let over = stage == "done";
    serde_json::json!({
        "id": REQUEST, "scenario": scenario(), "requestedAt": "2026-10-11T10:00:00+02:00",
        "requestedBy": "ci", "variables": {"USER": "bob"}, "comment": "smoke",
        "outcome": "accepted", "error": null, "stage": stage,
        "stageAt": "2026-10-11T10:00:05+02:00",
        "queueReason": if stage == "sleeping" { Some("noFreeRobot") } else { None },
        "startedAt": if stage == "sleeping" { None } else { Some("2026-10-11T10:00:05+02:00") },
        "endedAt": if over { Some("2026-10-11T10:00:35+02:00") } else { None },
        "expectedEndAt": if over { None } else { Some("2026-10-11T10:00:40+02:00") },
        "terminal": over,
        "runOutcome": if over { Some("succeeded") } else { None },
        "run": if over {
            serde_json::json!({"id": RUN, "outcome": "succeeded", "durationMs": 30000})
        } else { serde_json::Value::Null },
        "withdrawnAt": null, "withdrawnBy": null, "warnings": []
    })
}

async fn mount_trigger(server: &MockServer) {
    Mock::given(method("POST"))
        .and(path(format!("/v2/scenarios/{SCENARIO}/run-requests")))
        .and(header_exists("Idempotency-Key"))
        .and(body_json(
            serde_json::json!({"variables": {"USER": "bob"}, "comment": "smoke"}),
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(request("sleeping")))
        .expect(1)
        .mount(server)
        .await;
}

const TRIGGER: [&str; 8] = [
    "runs",
    "trigger",
    SCENARIO,
    "--var",
    "USER=bob",
    "--comment",
    "smoke",
    "--wait",
];

#[tokio::test(flavor = "multi_thread")]
async fn trigger_waits_until_the_request_is_terminal() {
    let server = MockServer::start().await;
    mount_trigger(&server).await;
    // The read is held by the API: 25 seconds under the default 30 second timeout.
    Mock::given(method("GET"))
        .and(path(format!("/v2/run-requests/{REQUEST}")))
        .and(query_param("wait", "25"))
        .respond_with(ResponseTemplate::new(200).set_body_json(request("done")))
        .expect(1)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(TRIGGER)
        .assert()
        .success()
        .stdout(predicate::str::contains("Requested run"))
        .stdout(predicate::str::contains("accepted (sleeping, noFreeRobot)"))
        .stdout(predicate::str::contains(
            "Final: accepted (done), run succeeded",
        ))
        .stdout(predicate::str::contains(format!("Run:   {RUN} (30.0s)")));
}

#[tokio::test(flavor = "multi_thread")]
async fn trigger_follows_a_request_that_is_done_but_not_yet_terminal() {
    let server = MockServer::start().await;
    mount_trigger(&server).await;
    // `done` without `terminal`: the run ended, its result is not known yet.
    let mut pending = request("done");
    pending["terminal"] = false.into();
    pending["runOutcome"] = serde_json::Value::Null;
    pending["run"] = serde_json::Value::Null;
    Mock::given(method("GET"))
        .and(path(format!("/v2/run-requests/{REQUEST}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(request("running")))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/run-requests/{REQUEST}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(pending))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/run-requests/{REQUEST}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(request("done")))
        .expect(1)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(TRIGGER)
        .assert()
        .success()
        .stderr(predicate::str::contains("accepted (running)"))
        .stderr(predicate::str::contains("accepted (done)"))
        .stdout(predicate::str::contains(
            "Final: accepted (done), run succeeded",
        ));
}

#[tokio::test(flavor = "multi_thread")]
async fn trigger_wait_json_keeps_the_run_outcome() {
    let server = MockServer::start().await;
    mount_trigger(&server).await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/run-requests/{REQUEST}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(request("done")))
        .expect(1)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    let out = cmd(&server, &dir)
        .args(TRIGGER)
        .arg("--json")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let json: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(json, request("done"));
}

#[tokio::test(flavor = "multi_thread")]
async fn trigger_wait_gives_up_at_the_deadline() {
    let server = MockServer::start().await;
    mount_trigger(&server).await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/run-requests/{REQUEST}")))
        .and(query_param("wait", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(request("running")))
        .expect(1..)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(TRIGGER)
        .args(["--wait-timeout", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("still running after 1s"))
        .stderr(predicate::str::contains(format!(
            "2bec runs requests get {REQUEST}"
        )));
}

#[tokio::test(flavor = "multi_thread")]
async fn trigger_does_not_wait_on_a_refused_request() {
    let server = MockServer::start().await;
    let mut refused = request("sleeping");
    refused["outcome"] = "refused".into();
    refused["stage"] = serde_json::Value::Null;
    refused["queueReason"] = serde_json::Value::Null;
    refused["error"] = "a run is already queued".into();
    refused["terminal"] = true.into();
    Mock::given(method("POST"))
        .and(path(format!("/v2/scenarios/{SCENARIO}/run-requests")))
        .respond_with(ResponseTemplate::new(201).set_body_json(refused))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(TRIGGER)
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Final: refused: a run is already queued",
        ));
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_get_shows_the_run_it_produced() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/run-requests/{REQUEST}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(request("done")))
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "requests", "get", REQUEST])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Outcome:   accepted (done), run succeeded",
        ))
        .stdout(predicate::str::contains(
            "Ended:     2026-10-11T10:00:35+02:00",
        ))
        .stdout(predicate::str::contains(format!(
            "Run:       {RUN} (30.0s)"
        )));

    cmd(&server, &dir)
        .args(["runs", "requests", "get", REQUEST, "--jq", ".run.id"])
        .assert()
        .success()
        .stdout(predicate::str::contains(RUN));
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_list_has_a_run_column() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/run-requests"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "items": [request("done"), request("sleeping")], "nextCursor": null
        })))
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "requests", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("accepted\tdone\tsucceeded\tci"))
        .stdout(predicate::str::contains("accepted\tsleeping\t-\tci"));
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_withdraw_takes_a_queued_request_back() {
    let server = MockServer::start().await;
    let mut withdrawn = request("sleeping");
    withdrawn["outcome"] = "withdrawn".into();
    withdrawn["queueReason"] = serde_json::Value::Null;
    withdrawn["terminal"] = true.into();
    withdrawn["withdrawnAt"] = "2026-10-11T10:00:20+02:00".into();
    withdrawn["withdrawnBy"] = "ci".into();
    Mock::given(method("DELETE"))
        .and(path(format!("/v2/run-requests/{REQUEST}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(withdrawn))
        .expect(2)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "requests", "withdraw", REQUEST])
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(
            "Withdrew request {REQUEST} of Login: withdrawn (sleeping)"
        )));

    cmd(&server, &dir)
        .args([
            "runs",
            "requests",
            "withdraw",
            REQUEST,
            "--jq",
            ".withdrawnBy",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"ci\""));
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_withdraw_says_why_it_was_refused() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path(format!("/v2/run-requests/{REQUEST}")))
        .respond_with(
            ResponseTemplate::new(409)
                .insert_header("content-type", "application/problem+json")
                .set_body_json(serde_json::json!({
                    "type": "urn:pegas:problem:run-request-not-withdrawable",
                    "title": "The request cannot be withdrawn.", "status": 409,
                    "detail": "The run was dispatched to a robot.", "reason": "dispatched"
                })),
        )
        .expect(1)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "requests", "withdraw", REQUEST])
        .assert()
        .code(5)
        .stderr(predicate::str::contains(
            "The run was dispatched to a robot. (run-request-not-withdrawable: dispatched)",
        ));
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_withdraw_checks_the_id_and_the_scope() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path(format!("/v2/run-requests/{REQUEST}")))
        .respond_with(problem("scope-missing", 403))
        .expect(1)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "requests", "withdraw", "nope"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("run request id"));

    cmd(&server, &dir)
        .args(["runs", "requests", "withdraw", REQUEST])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("runs:request"));
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_state_shows_the_open_request_and_typical_duration() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/scenarios/{SCENARIO}/run-requests")))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "scenario": scenario(), "active": true, "jobActive": true, "schedulable": false,
            "notSchedulableReason": "pending", "paused": false, "pausedSince": null,
            "inOffPeriod": false, "offPeriodEnd": null, "variables": [],
            "quota": {"limit": 5, "windowMinutes": 60, "minIntervalMinutes": 2,
                      "usedInWindow": 1, "remaining": 4, "allowed": true, "nextAllowedAt": null},
            "typicalDurationMs": 32000,
            "open": [request("sleeping")],
            "recent": [request("sleeping")]
        })))
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "requests", "state", SCENARIO])
        .assert()
        .success()
        .stdout(predicate::str::contains("Typical run: 32.0s"))
        .stdout(predicate::str::contains(format!(
            "Open:        {REQUEST} accepted (sleeping, noFreeRobot)"
        )));

    cmd(&server, &dir)
        .args([
            "runs",
            "requests",
            "state",
            SCENARIO,
            "--jq",
            ".open | length",
        ])
        .assert()
        .success()
        .stdout(predicate::function(|s: &str| s.trim_end() == "1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn get_names_the_request_a_run_came_from() {
    let server = MockServer::start().await;
    let mut run = run_item(RUN, "ok");
    run["endedAt"] = serde_json::Value::Null;
    run["steps"] = serde_json::json!([]);
    run["failure"] = serde_json::Value::Null;
    run["artifacts"] = serde_json::json!([]);
    run["commentCount"] = 0.into();
    run["requestId"] = REQUEST.into();
    Mock::given(method("GET"))
        .and(path(format!("/v2/runs/{RUN}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(run))
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "get", RUN])
        .assert()
        .success()
        .stdout(predicate::str::contains(format!("Request:     {REQUEST}")));
}

#[tokio::test(flavor = "multi_thread")]
async fn trigger_quota_is_reported_as_an_api_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("/v2/scenarios/{SCENARIO}/run-requests")))
        .respond_with(problem("run-quota", 429))
        .expect(1)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["runs", "trigger", SCENARIO])
        .assert()
        .code(5)
        .stderr(predicate::str::contains("(run-quota)"));
}
