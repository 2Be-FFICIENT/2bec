//! End-to-end tests of `2bec data-exports` against a mock API. No network.

use crate::common::IsolatedEnv;
use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "2bef_live_abcdefghijklmnopqrstuvwxyz012345";
const EXPORT: &str = "11111111-1111-4111-8111-111111111111";
const RUN: &str = "22222222-2222-4222-8222-222222222222";

fn period() -> serde_json::Value {
    serde_json::json!({"from": "2026-10-05T00:00:00+02:00", "to": "2026-10-12T00:00:00+02:00",
        "label": "2026-W41"})
}

fn export() -> serde_json::Value {
    serde_json::json!({
        "id": EXPORT, "name": "Weekly runs", "description": "Runs of the week", "cadence": "weekly",
        "recipients": ["ops@example.com", "bi@example.com"], "language": "en", "active": false,
        "state": "disabled", "disabledReason": "key-revoked",
        "disabledAt": "2026-10-13T08:00:00+02:00", "keyName": "exports",
        "lastRun": {"id": RUN, "period": period(), "status": "succeeded", "error": null,
                    "startedAt": "2026-10-12T06:00:00+02:00", "durationMs": 4200, "lines": 1500,
                    "bytes": 20480, "delivery": "sent", "deliveryError": null},
        "createdAt": "2026-01-01T00:00:00+00:00", "updatedAt": null
    })
}

fn detail() -> serde_json::Value {
    let mut e = export();
    e["script"] = "const rows = api.runs();\nwrite(rows);\n".into();
    e["parameters"] = "{\"scenario\":\"login\"}".into();
    e["template"] = "runs".into();
    e
}

fn run(log: bool, file_name: &str) -> serde_json::Value {
    serde_json::json!({
        "id": RUN, "export": EXPORT, "trigger": "schedule", "period": period(),
        "status": "succeeded", "error": null, "startedAt": "2026-10-12T06:00:00+02:00",
        "endedAt": "2026-10-12T06:00:04+02:00", "durationMs": 4200, "apiCalls": 12,
        "lines": 1500, "bytes": 20480, "fileName": file_name, "hasFile": true,
        "delivery": "sent", "deliveryError": null, "recipients": ["ops@example.com"],
        "log": if log { "read 1500 runs\nwrote the file\n".into() } else { serde_json::Value::Null }
    })
}

fn problem(code: &str, status: u16) -> ResponseTemplate {
    ResponseTemplate::new(status)
        .insert_header("content-type", "application/problem+json")
        .set_body_json(serde_json::json!({
            "type": format!("urn:pegas:problem:{code}"), "title": "T", "status": status,
            "detail": "D"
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
async fn list_prints_each_export_with_its_last_run() {
    let server = MockServer::start().await;
    let mut never_ran = export();
    never_ran["name"] = "Monthly SLA".into();
    never_ran["state"] = "active".into();
    never_ran["disabledReason"] = serde_json::Value::Null;
    never_ran["lastRun"] = serde_json::Value::Null;
    Mock::given(method("GET"))
        .and(path("/v2/data-exports"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "items": [never_ran.clone(), export()], "next": null, "total": 2
        })))
        .expect(2)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["data-exports", "list"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with(
            "ID\tNAME\tCADENCE\tSTATE\tLAST RUN\tSTATUS\tDELIVERY\tRECIPIENTS\n",
        ))
        .stdout(predicate::str::contains(format!(
            "{EXPORT}\tMonthly SLA\tweekly\tactive\t-\t-\t-\tops@example.com, bi@example.com\n"
        )))
        .stdout(predicate::str::contains(format!(
            "{EXPORT}\tWeekly runs\tweekly\tdisabled (key-revoked)\t2026-10-12 06:00\tsucceeded\tsent\t"
        )));
    let out = cmd(&server, &dir)
        .args(["data-exports", "list", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out).unwrap(),
        serde_json::json!([never_ran, export()])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn get_prints_the_export_and_its_script_on_request() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/data-exports/{EXPORT}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(detail()))
        .expect(3)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["data-exports", "get", EXPORT])
        .assert()
        .success()
        .stdout(predicate::str::contains("Name:        Weekly runs\n"))
        .stdout(predicate::str::contains(
            "State:       disabled (key-revoked) since 2026-10-13 08:00\n",
        ))
        .stdout(predicate::str::contains("Template:    runs\n"))
        .stdout(predicate::str::contains(
            "Script:      2 lines (print it with --script)\n",
        ))
        .stdout(predicate::str::contains(format!(
            "Last run:    {RUN} 2026-10-12 06:00, succeeded (1500 lines, 20.5 kB), delivery sent\n"
        )));
    cmd(&server, &dir)
        .args(["data-exports", "get", EXPORT, "--script"])
        .assert()
        .success()
        .stdout("const rows = api.runs();\nwrite(rows);\n");
    let out = cmd(&server, &dir)
        .args(["data-exports", "get", EXPORT, "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out).unwrap(),
        detail()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn runs_lists_them_and_run_prints_the_log() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/data-exports/{EXPORT}/runs")))
        .and(query_param("limit", "50"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "items": [run(false, "runs-2026-W41.csv")], "next": null, "total": 1
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/data-exports/{EXPORT}/runs/{RUN}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(run(true, "runs-2026-W41.csv")))
        .expect(2)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["data-exports", "runs", EXPORT])
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(
            "{RUN}\t2026-10-12 06:00\t2026-W41\tschedule\tsucceeded\t4.2s\t1500\t20.5 kB\tsent\tkept\n"
        )));
    cmd(&server, &dir)
        .args(["data-exports", "run", EXPORT, RUN])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Figures:    1500 lines, 20.5 kB, 12 API calls\n",
        ))
        .stdout(predicate::str::contains(
            "File:       runs-2026-W41.csv (kept)\n",
        ))
        .stdout(predicate::str::contains(
            "Log\n  read 1500 runs\n  wrote the file\n",
        ));
    let out = cmd(&server, &dir)
        .args(["data-exports", "run", EXPORT, RUN, "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out).unwrap(),
        run(true, "runs-2026-W41.csv")
    );
}

async fn mount_file(server: &MockServer, file_name: &str) {
    Mock::given(method("GET"))
        .and(path(format!("/v2/data-exports/{EXPORT}/runs/{RUN}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(run(true, file_name)))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/data-exports/{EXPORT}/runs/{RUN}/file")))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/csv")
                .set_body_bytes(b"a;b\r\n1;2\r\n".to_vec()),
        )
        .mount(server)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn file_is_saved_under_its_own_name_or_where_asked() {
    let server = MockServer::start().await;
    mount_file(&server, "runs-2026-W41.csv").await;
    let dir = TempDir::new().unwrap();
    let work = TempDir::new().unwrap();

    cmd(&server, &dir)
        .current_dir(work.path())
        .args(["data-exports", "file", EXPORT, RUN])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "Saved runs-2026-W41.csv (10 bytes)",
        ));
    assert_eq!(
        std::fs::read(work.path().join("runs-2026-W41.csv")).unwrap(),
        b"a;b\r\n1;2\r\n"
    );

    let out = cmd(&server, &dir)
        .current_dir(work.path())
        .args(["data-exports", "file", EXPORT, RUN, "-o", "-"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(out, b"a;b\r\n1;2\r\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_name_with_a_path_stays_in_the_current_folder() {
    let server = MockServer::start().await;
    mount_file(&server, "../../escape/evil.csv").await;
    let dir = TempDir::new().unwrap();
    let outer = TempDir::new().unwrap();
    let work = outer.path().join("a").join("b");
    std::fs::create_dir_all(&work).unwrap();

    cmd(&server, &dir)
        .current_dir(&work)
        .args(["data-exports", "file", EXPORT, RUN])
        .assert()
        .success();
    assert!(work.join("evil.csv").exists());
    assert!(!outer.path().join("escape").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn refusals_are_reported_and_ids_checked() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/data-exports"))
        .respond_with(problem("data-exports-not-enabled", 403))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/data-exports/{EXPORT}")))
        .respond_with(problem("scope-missing", 403))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/data-exports/{EXPORT}/runs/{RUN}/file")))
        .respond_with(problem("no-file", 404))
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["data-exports", "list"])
        .assert()
        .code(5)
        .stderr(predicate::str::contains("(data-exports-not-enabled)"));
    cmd(&server, &dir)
        .args(["data-exports", "get", EXPORT])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("exports:read"));
    let target = dir.path().join("gone.csv");
    cmd(&server, &dir)
        .args(["data-exports", "file", EXPORT, RUN, "-o"])
        .arg(&target)
        .assert()
        .code(5)
        .stderr(predicate::str::contains("(no-file)"));
    assert!(!target.exists());
    cmd(&server, &dir)
        .args(["data-exports", "run", EXPORT, "last"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("run id must be a GUID"));
}
