# Graduate Role Eligibility Checker (Rust)

Paste in a graduate job posting; get an **apply / skip / verify** verdict for a
saved applicant profile, with the exact quoted wording behind it.

Built for a real constraint: filtering Australian and Thai graduate roles by
visa eligibility (Thai work rights, Australian subclass 485 eligibility,
course completion June 2027) during the Feb–Mar 2027 application peak.

> This tool surfaces eligibility wording and flags ambiguity. It is not
> immigration advice.

**Live demo:** https://eligibility-checker-w8ce.onrender.com
(free tier — first load after idle can take about a minute to wake).

## Why Rust

The verdict logic is a state machine over eligibility categories, and Rust
makes it exhaustive: `WorkRights` and `Verdict` are enums, so adding a new
category breaks the build until the rule layer handles it. No silent
fall-through, no false "apply" from an unhandled case.

## Design

- **The LLM extracts facts; deterministic code decides.** Model output must
  fit the `Extraction` schema; off-schema output is rejected, retried once,
  then fails visibly (`src/extraction.rs`, `src/schema.rs`).
- **Conservative verdicts.** The costly error is a false "apply", so ambiguous
  wording ("full, unlimited working rights") resolves to *verify*, never
  *apply* (`src/rules.rs`).
- **No verdict without evidence.** Every assessment quotes the posting.

## Status: Weekend 2 scaffold (24 Dec 2026, ahead of 26–27 Dec)

The core (schema, rules, baseline extractor) is still pure `std`; the web
layer adds only `axum` + `tokio`. Request/response JSON reuses the
hand-rolled parser and `Assessment::to_json`, so there is no `serde` yet.

Working now:

- Schema + profile model, exhaustive verdict rules, LLM extraction prompt and
  strict JSON validation
- A keyword baseline extractor so the pipeline runs today; its failures on
  the eval set will justify (and benchmark) the LLM extractor
- CLI + web UI over the same pipeline, 5 example postings modelled on real
  eligibility patterns (485 accepted, citizens/PR only, Thai authorisation,
  ambiguous "unlimited", not stated)
- 11 tests: 8 integration + 3 endpoint tests (`POST /assess` returns `apply`
  for the 485 example and `verify` for the ambiguous one; `GET /healthz`)

```bash
cargo test
cargo run -- examples/01-485-accepted.txt
cat posting.txt | cargo run -- -
cargo run -- posting.txt --thai-citizen yes
```

### Web UI

```bash
cargo run --bin web            # http://127.0.0.1:8080
PORT=3000 cargo run --bin web  # PORT env var, default 8080
```

`GET /` serves one page (paste posting, Thai citizen yes/no/unknown, submit;
renders verdict, reasons, and quoted evidence). `POST /assess` accepts
`{"text": "...", "thai_citizen": "yes"|"no"|"unknown"}` and returns the
assessment JSON. `GET /healthz` returns `ok`. Requests are logged to stdout
as one JSON line each (method, path, status, latency — never posting text).

### Docker

```bash
docker build -t eligibility-checker .
docker run --rm -p 8080:8080 eligibility-checker
```

Multi-stage build, slim runtime, non-root user, `PORT` from the environment.
Deployed on Render (Singapore, free tier) from this repo's `render.yaml`:
https://eligibility-checker-w8ce.onrender.com

## Next (from the project brief)

- **Weekend 2 (26–27 Dec):** done — web UI, Docker, deployed demo linked
  above. Saved postings in SQLite were cut, as planned.
- **Weekend 3:** 30-posting hand-labelled evaluation set from the target
  employer list; report extraction accuracy, verdict accuracy, and false-
  "apply" rate here. No metrics are claimed before they are measured.

## Example

Input posting excerpt:

> Applicants on a subclass 485 Temporary Graduate visa are welcome to apply,
> including before the visa is granted if you are confident of eligibility.
> Apply by 14 March 2027.

Output (abridged):

```json
{
  "verdict": "apply",
  "reasons": [
    "Deadline 2027-03-14 is still ahead.",
    "Subclass 485 explicitly accepted and you are eligible to apply for one."
  ]
}
```

The same posting with "full, unlimited working rights" instead returns
`"verdict": "verify"` — ambiguity is flagged, never guessed.

## Architecture

```
posting text
    │
    ▼
extraction.rs   LLM prompt + strict JSON schema validation (retry once,
    │           then fail visibly) · keyword baseline for offline runs
    ▼
schema.rs       Extraction / Profile / Assessment, WorkRights + Verdict enums
    │
    ▼
rules.rs        exhaustive match: every eligibility category handled,
    │           or the build breaks
    ▼
main.rs         CLI, JSON verdict on stdout
web.rs          axum layer: GET /, POST /assess, GET /healthz (bin/web.rs)
```

## Sister repository

The same project implemented in Python:
[eligibility-checker-python](https://github.com/hbeat/eligibility-checker-python).
Comparing the two implementations — and benchmarking the keyword baseline
against LLM extraction on a hand-labelled evaluation set — is part of the
project.
