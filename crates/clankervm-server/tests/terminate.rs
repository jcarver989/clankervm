mod support;

use clankervm_server::HookServerError;
use reqwest::StatusCode;
use serde_json::json;
use std::time::Duration;
use std::{fs, io};
use support::{RunScriptBuilder, TestServerBuilder};
use tempfile::tempdir;

#[tokio::test]
async fn terminate_runs_once_after_the_run_exits_and_before_replying() -> io::Result<()> {
    let dir = tempdir()?;
    let output = dir.path().join("output");
    let script = RunScriptBuilder::new("run").build();
    let check =
        r#"test -s "$TERMINATED"; printf '%s:%s' "$AWS_LAMBDA_MICROVM_ID" "$VALUE" >> "$OUTPUT""#;
    let server = TestServerBuilder::new()
        .terminate_command(json!({
            "command": "/bin/sh",
            "args": ["-ec", check],
            "environment": {"OUTPUT": output, "VALUE": "hook", "AWS_LAMBDA_MICROVM_ID": "ignored"}
        }))
        .start()
        .await;
    let mut payload = script.payload();
    payload["environment"]["VALUE"] = json!("run");
    assert_eq!(server.run(payload).await.status, StatusCode::OK);
    script.pids().await;
    let (first, second) = tokio::join!(server.post("/terminate"), server.post("/terminate"));
    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(second.status, StatusCode::OK);
    assert_eq!(fs::read_to_string(output)?, "microvm-123:hook");
    server.wait().await.map_err(io::Error::other)
}

#[tokio::test]
async fn terminating_while_suspended_uses_the_latest_restart_environment() -> io::Result<()> {
    let dir = tempdir()?;
    let output = dir.path().join("output");
    let server = TestServerBuilder::new()
        .terminate_command(json!({
            "command": "/bin/sh", "args": ["-ec", r#"printf %s "$VALUE" >> "$OUTPUT""#],
            "environment": {"OUTPUT": output}
        }))
        .start()
        .await;
    let mut payload =
        json!({"command": "sleep", "args": ["60"], "environment": {"VALUE": "first"}});
    assert_eq!(server.run(payload.clone()).await.status, StatusCode::OK);
    payload["environment"]["VALUE"] = json!("second");
    assert_eq!(server.restart(payload).await.status, StatusCode::OK);
    assert_eq!(server.post("/suspend").await.status, StatusCode::OK);
    assert!(!output.exists());
    assert_eq!(server.post("/terminate").await.status, StatusCode::OK);
    assert_eq!(fs::read_to_string(output)?, "second");
    server.wait().await.map_err(io::Error::other)
}

#[tokio::test]
async fn termination_before_run_skips_the_command() -> Result<(), HookServerError> {
    let server = TestServerBuilder::new()
        .terminate_command(json!({"command": "/bin/false"}))
        .start()
        .await;
    assert_eq!(server.post("/terminate").await.status, StatusCode::OK);
    server.wait().await
}

#[tokio::test]
async fn termination_failure_is_reported_to_the_caller_and_server() {
    let server = TestServerBuilder::new()
        .terminate_command(json!({"command": "/bin/false"}))
        .start()
        .await;
    assert_eq!(
        server
            .post_json("/run", json!({"microvmId": "standby"}))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        server.post("/terminate").await.status,
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert!(matches!(
        server.wait().await,
        Err(HookServerError::Terminate(_))
    ));
}

#[tokio::test]
async fn invalid_terminate_payload_does_not_expose_secrets() {
    let secret = "terminate-secret-that-must-not-leak";
    let server = TestServerBuilder::new()
        .terminate_grace_period(Duration::from_secs(1))
        .terminate_command(json!({"command": "/bin/true", "environment": secret}))
        .start_process();
    let output = server.wait_with_output().await;
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("invalid terminate hook payload"));
    assert!(!stderr.contains(secret));
    assert!(!String::from_utf8_lossy(&output.stdout).contains(secret));
}

#[tokio::test]
async fn child_exit_is_not_a_terminate_request() -> Result<(), HookServerError> {
    let server = TestServerBuilder::new()
        .terminate_command(json!({"command": "/bin/false"}))
        .start()
        .await;
    assert_eq!(
        server.run(json!({"command": "/bin/true"})).await.status,
        StatusCode::OK
    );
    server.wait().await
}
