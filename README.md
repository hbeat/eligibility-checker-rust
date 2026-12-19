# Graduate Role Eligibility Checker (Rust)

Paste in a graduate job posting; get an **apply / skip / verify** verdict for a
saved applicant profile, with the exact quoted wording behind it.

Built for a real constraint: filtering Australian and Thai graduate roles by
visa eligibility (Thai work rights, Australian subclass 485 eligibility,
course completion June 2027) during the Feb–Mar 2027 application peak.

> This tool surfaces eligibility wording and flags ambiguity. It is not
> immigration advice.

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

## Status: Weekend 1 scaffold (19 Dec 2026)

Working now, zero dependencies (pure `std`), so it builds offline:

- Schema + profile model, exhaustive verdict rules, LLM extraction prompt and
  strict JSON validation, a small hand-rolled JSON parser (swap for
  `serde_json` in Weekend 2)
- A keyword baseline extractor so the pipeline runs today; its failures on
  the eval set will justify (and benchmark) the LLM extractor
- CLI + 5 example postings modelled on real eligibility patterns
  (485 accepted, citizens/PR only, Thai authorisation, ambiguous "unlimited",
  not stated) + 8 integration tests

```bash
cargo test
cargo run -- examples/01-485-accepted.txt
cat posting.txt | cargo run -- -
cargo run -- posting.txt --thai-citizen yes
```

## Next (from the project brief)

- **Weekend 2:** minimal web UI (axum + serde), saved postings in SQLite,
  Docker + CI + deploy, structured logging, health endpoint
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
```

## Sister repository

The same project implemented in Python:
[eligibility-checker-python](https://github.com/hbeat/eligibility-checker-python).
Comparing the two implementations — and benchmarking the keyword baseline
against LLM extraction on a hand-labelled evaluation set — is part of the
project.
