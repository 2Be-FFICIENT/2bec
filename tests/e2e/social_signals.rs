//! End-to-end tests of `2bec social-signals` against a mock API. No network.

use crate::common::IsolatedEnv;
use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;
use wiremock::matchers::{method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "2bef_live_abcdefghijklmnopqrstuvwxyz012345";
const EDITION: &str = "11111111-1111-4111-8111-111111111111";

fn row() -> serde_json::Value {
    serde_json::json!({
        "id": EDITION, "cadence": "week", "period": "2026-W41", "firstDay": "2026-10-05",
        "lastDay": "2026-10-11", "version": 2, "publishedAt": "2026-10-12T09:00:00+02:00"
    })
}

fn edition(annex: bool) -> serde_json::Value {
    let mut e = row();
    e["title"] = "Signaux sociaux".into();
    e["subtitle"] = "Semaine 41".into();
    e["slides"] = 6.into();
    e["annexSections"] = 3.into();
    e["messagesRead"] = 420.into();
    e["messagesCounted"] = 37.into();
    e["sources"] = serde_json::json!([
        {"source": "appStore", "read": 120, "counted": 25},
        {"source": "twitter", "read": 300, "counted": 12}
    ]);
    e["deck"] = "1. Connexion impossible\n2. Lenteurs\n".into();
    e["annex"] = if annex {
        "Annexe : connexion impossible\n".into()
    } else {
        serde_json::Value::Null
    };
    e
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
async fn list_prints_the_published_editions() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/social-signals"))
        .and(query_param("limit", "50"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "items": [row()], "next": null, "total": 1
        })))
        .expect(2)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["social-signals", "list"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with(
            "ID\tPERIOD\tCADENCE\tFIRST DAY\tLAST DAY\tVERSION\tPUBLISHED\n",
        ))
        .stdout(predicate::str::contains(format!(
            "{EDITION}\t2026-W41\tweek\t2026-10-05\t2026-10-11\t2\t2026-10-12 09:00\n"
        )));
    let out = cmd(&server, &dir)
        .args(["social-signals", "list", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out).unwrap(),
        serde_json::json!([row()])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn get_prints_the_deck_and_adds_the_annex_on_request() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/social-signals/{EDITION}")))
        .and(query_param_is_missing("include"))
        .respond_with(ResponseTemplate::new(200).set_body_json(edition(false)))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/social-signals/{EDITION}")))
        .and(query_param("include", "annex"))
        .respond_with(ResponseTemplate::new(200).set_body_json(edition(true)))
        .expect(2)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["social-signals", "get", EDITION])
        .assert()
        .success()
        .stdout(predicate::str::contains("Title:      Signaux sociaux\n"))
        .stdout(predicate::str::contains(
            "Period:     2026-W41 (week, 2026-10-05 to 2026-10-11)\n",
        ))
        .stdout(predicate::str::contains(
            "Version:    2, published 2026-10-12 09:00\n",
        ))
        .stdout(predicate::str::contains(
            "Messages:   420 read, 37 counted as signals\n",
        ))
        .stdout(predicate::str::contains("appStore\t120\t25\n"))
        .stdout(predicate::str::contains(
            "1. Connexion impossible\n2. Lenteurs\n",
        ))
        .stdout(predicate::str::contains("Annexe").not());

    cmd(&server, &dir)
        .args(["social-signals", "get", EDITION, "--annex"])
        .assert()
        .success()
        .stdout(predicate::str::ends_with(
            "2. Lenteurs\n\nAnnexe : connexion impossible\n",
        ));
    let out = cmd(&server, &dir)
        .args(["social-signals", "get", EDITION, "--annex", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out).unwrap(),
        edition(true)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn pdf_downloads_the_deck_or_the_annex() {
    let server = MockServer::start().await;
    for (file, body) in [("deck.pdf", "%PDF-deck"), ("annex.pdf", "%PDF-annex")] {
        Mock::given(method("GET"))
            .and(path(format!("/v2/social-signals/{EDITION}/{file}")))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("content-type", "application/pdf")
                    .set_body_bytes(body.as_bytes().to_vec()),
            )
            .expect(1)
            .mount(&server)
            .await;
    }
    let dir = TempDir::new().unwrap();
    let deck = dir.path().join("deck.pdf");

    cmd(&server, &dir)
        .args(["social-signals", "pdf", EDITION, "-o"])
        .arg(&deck)
        .assert()
        .success();
    assert_eq!(std::fs::read(&deck).unwrap(), b"%PDF-deck");
    let out = cmd(&server, &dir)
        .args(["social-signals", "pdf", EDITION, "--annex", "-o", "-"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(out, b"%PDF-annex");
}

#[tokio::test(flavor = "multi_thread")]
async fn refusals_are_reported_and_ids_checked() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/social-signals"))
        .respond_with(problem("social-signals-not-enabled", 403))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/social-signals/{EDITION}")))
        .respond_with(problem("scope-missing", 403))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v2/social-signals/{EDITION}/deck.pdf")))
        .respond_with(problem("not-found", 404))
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    cmd(&server, &dir)
        .args(["social-signals", "list"])
        .assert()
        .code(5)
        .stderr(predicate::str::contains("(social-signals-not-enabled)"));
    cmd(&server, &dir)
        .args(["social-signals", "get", EDITION])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("metrics:read"));
    let target = dir.path().join("none.pdf");
    cmd(&server, &dir)
        .args(["social-signals", "pdf", EDITION, "-o"])
        .arg(&target)
        .assert()
        .code(5)
        .stderr(predicate::str::contains("(not-found)"));
    assert!(!target.exists());
    cmd(&server, &dir)
        .args(["social-signals", "get", "2026-W41"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("edition id must be a GUID"));
}
