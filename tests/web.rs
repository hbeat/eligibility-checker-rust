//! Weekend 2 endpoint tests: POST /assess over the real axum router
//! (tower ServiceExt, no socket), with a fixed "today" so verdicts do not
//! depend on the date the tests happen to run.

use std::path::PathBuf;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use eligibility_checker::json::escape;
use eligibility_checker::web::app_with_today;
use tower::ServiceExt;

const TODAY: &str = "2026-12-19";

async fn assess_example(filename: &str) -> (StatusCode, String) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join(filename);
    let text = std::fs::read_to_string(path).expect("example posting exists");
    let body = format!(
        "{{\"text\":\"{}\",\"thai_citizen\":\"unknown\"}}",
        escape(&text)
    );
    let response = app_with_today(TODAY.to_string())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/assess")
                .header("content-type", "application/json")
                .body(Body::from(body))
                .expect("request builds"),
        )
        .await
        .expect("router responds");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body reads");
    (status, String::from_utf8(bytes.to_vec()).expect("utf8 body"))
}

#[tokio::test]
async fn post_assess_485_accepted_returns_apply() {
    let (status, body) = assess_example("01-485-accepted.txt").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("\"verdict\": \"apply\""), "body: {body}");
}

#[tokio::test]
async fn post_assess_ambiguous_unlimited_returns_verify() {
    let (status, body) = assess_example("04-ambiguous-unlimited.txt").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("\"verdict\": \"verify\""), "body: {body}");
}

#[tokio::test]
async fn get_healthz_is_ok() {
    let response = app_with_today(TODAY.to_string())
        .oneshot(
            Request::builder()
                .uri("/healthz")
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("router responds");
    assert_eq!(response.status(), StatusCode::OK);
}
