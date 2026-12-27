//! Weekend 2 web layer: a thin axum wrapper over the existing pipeline.
//!
//! No verdict logic lives here. `POST /assess` runs exactly what the CLI
//! runs — `assess(extract_baseline(&text), &profile, &today)` — and returns
//! `Assessment::to_json()`. Request JSON is parsed with the crate's existing
//! hand-rolled parser, so the only new dependencies are axum + tokio.

use std::time::Instant;

use axum::body::Bytes;
use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;

use crate::extraction::extract_baseline;
use crate::json::{escape, parse, Json};
use crate::rules::assess;
use crate::schema::Profile;

/// Router with "today" taken from the system clock.
pub fn app() -> Router {
    app_with_today(today_iso())
}

/// Router with an explicit `today` (YYYY-MM-DD), so endpoint tests are
/// deterministic regardless of when they run.
pub fn app_with_today(today: String) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/assess", post(assess_posting))
        .route("/healthz", get(healthz))
        .layer(middleware::from_fn(log_request))
        .with_state(today)
}

/// Structured request log: method, path, status, latency. Never the body —
/// pasted posting text does not belong in logs.
async fn log_request(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let started = Instant::now();
    let response = next.run(request).await;
    println!(
        "{{\"method\":\"{}\",\"path\":\"{}\",\"status\":{},\"latency_ms\":{}}}",
        method,
        escape(&path),
        response.status().as_u16(),
        started.elapsed().as_millis()
    );
    response
}

async fn healthz() -> &'static str {
    "ok"
}

async fn index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

/// POST /assess  {"text": "<posting>", "thai_citizen": "yes"|"no"|"unknown"}
/// `thai_citizen` also accepts true/false/null; anything else is unknown.
async fn assess_posting(State(today): State<String>, body: Bytes) -> Response {
    let raw = match std::str::from_utf8(&body) {
        Ok(raw) => raw,
        Err(_) => return error_json("request body must be UTF-8 JSON"),
    };
    let parsed = match parse(raw) {
        Ok(parsed) => parsed,
        Err(e) => return error_json(&format!("invalid JSON: {e}")),
    };
    let obj = match &parsed {
        Json::Object(map) => map,
        _ => return error_json("request body must be a JSON object"),
    };
    let text = match obj.get("text") {
        Some(Json::Str(text)) if !text.trim().is_empty() => text.clone(),
        _ => return error_json("field \"text\" (the posting) is required"),
    };
    let thai_citizen = match obj.get("thai_citizen") {
        Some(Json::Str(s)) if s == "yes" => Some(true),
        Some(Json::Str(s)) if s == "no" => Some(false),
        Some(Json::Bool(b)) => Some(*b),
        _ => None,
    };

    let profile = Profile {
        thai_citizen,
        ..Profile::default()
    };
    let assessment = assess(extract_baseline(&text), &profile, &today);
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        assessment.to_json(),
    )
        .into_response()
}

fn error_json(message: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        [(header::CONTENT_TYPE, "application/json")],
        format!("{{\"error\":\"{}\"}}", escape(message)),
    )
        .into_response()
}

fn today_iso() -> String {
    // Same no-date-crate derivation as the CLI (src/main.rs).
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

const INDEX_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Graduate Role Eligibility Checker</title>
<style>
  body { font-family: system-ui, sans-serif; margin: 2rem auto; max-width: 44rem; padding: 0 1rem; line-height: 1.5; }
  textarea { width: 100%; min-height: 12rem; }
  label { display: block; margin: 1rem 0 0.25rem; font-weight: 600; }
  button { margin-top: 1rem; padding: 0.5rem 1.25rem; font-size: 1rem; }
  #result { margin-top: 1.5rem; }
  .verdict { font-size: 1.4rem; font-weight: 700; text-transform: uppercase; }
  .apply { color: #137333; } .verify { color: #b06000; } .skip { color: #b3261e; }
  blockquote { border-left: 3px solid #ccc; margin: 0.5rem 0; padding-left: 0.75rem; color: #444; }
  .note { color: #555; font-size: 0.9rem; }
</style>
</head>
<body>
<h1>Graduate Role Eligibility Checker</h1>
<p>Paste a job posting; get an <strong>apply / skip / verify</strong> verdict
for the saved profile (Thai work rights, Australian subclass 485 eligible,
course completion June 2027), with the quoted wording behind it.</p>
<p class="note">This tool surfaces eligibility wording and flags ambiguity.
It is not immigration advice. Extraction here is the keyword baseline.</p>

<label for="posting">Job posting</label>
<textarea id="posting" placeholder="Paste the full posting text here"></textarea>

<label for="thai">Thai citizen?</label>
<select id="thai">
  <option value="unknown" selected>Unknown</option>
  <option value="yes">Yes</option>
  <option value="no">No</option>
</select>

<button id="submit" type="button">Check eligibility</button>
<div id="result" aria-live="polite"></div>

<script>
const result = document.getElementById('result');
function el(tag, text, cls) {
  const node = document.createElement(tag);
  if (text) node.textContent = text;
  if (cls) node.className = cls;
  return node;
}
document.getElementById('submit').addEventListener('click', async () => {
  result.replaceChildren(el('p', 'Checking...'));
  try {
    const response = await fetch('/assess', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        text: document.getElementById('posting').value,
        thai_citizen: document.getElementById('thai').value,
      }),
    });
    const data = await response.json();
    if (!response.ok) throw new Error(data.error || 'request failed');
    const out = [el('div', data.verdict, 'verdict ' + data.verdict)];
    const reasons = el('ul');
    for (const reason of data.reasons) reasons.append(el('li', reason));
    out.push(reasons);
    const ex = data.extraction;
    const evidence = [
      ['Work rights', ex.work_rights_quote],
      ['Deadline', ex.deadline_quote],
      ['Graduation window', ex.graduation_quote],
    ].filter(([, quote]) => quote);
    if (evidence.length) {
      out.push(el('h2', 'Evidence'));
      for (const [label, quote] of evidence) {
        out.push(el('p', label + ':'));
        out.push(el('blockquote', quote));
      }
    }
    result.replaceChildren(...out);
  } catch (err) {
    result.replaceChildren(el('p', 'Error: ' + err.message));
  }
});
</script>
</body>
</html>
"#;
