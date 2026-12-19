//! Weekend 1 tests: the five example postings must give the expected
//! verdicts, and the LLM-output parser must reject off-schema JSON.

use std::path::PathBuf;

use eligibility_checker::extraction::{extract_baseline, parse_extraction};
use eligibility_checker::{assess, Profile, Verdict};

const TODAY: &str = "2026-12-19";

fn verdict_for(filename: &str) -> Verdict {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join(filename);
    let text = std::fs::read_to_string(path).expect("example posting exists");
    assess(extract_baseline(&text), &Profile::default(), TODAY).verdict
}

#[test]
fn visa_485_accepted_is_apply() {
    assert_eq!(verdict_for("01-485-accepted.txt"), Verdict::Apply);
}

#[test]
fn citizens_pr_only_is_skip() {
    assert_eq!(verdict_for("02-citizens-pr-only.txt"), Verdict::Skip);
}

#[test]
fn thai_authorisation_is_apply() {
    assert_eq!(verdict_for("03-thai-authorisation.txt"), Verdict::Apply);
}

#[test]
fn ambiguous_unlimited_rights_is_verify() {
    assert_eq!(verdict_for("04-ambiguous-unlimited.txt"), Verdict::Verify);
}

#[test]
fn not_stated_is_verify() {
    assert_eq!(verdict_for("05-not-stated.txt"), Verdict::Verify);
}

#[test]
fn valid_llm_json_parses() {
    let extraction = parse_extraction(
        r#"{"employer": "Acme", "work_rights": "visa_485_accepted",
            "work_rights_quote": "485 holders welcome", "required_stack": ["Rust"]}"#,
    )
    .expect("valid extraction");
    assert_eq!(extraction.employer, "Acme");
    assert_eq!(extraction.required_stack, vec!["Rust".to_string()]);
}

#[test]
fn off_schema_llm_json_is_rejected() {
    assert!(parse_extraction(r#"{"work_rights": "probably_fine"}"#).is_err());
    assert!(parse_extraction(r#"{"surprise_field": true}"#).is_err());
}

#[test]
fn non_json_llm_output_is_rejected() {
    assert!(parse_extraction("Sure! Here is the extraction...").is_err());
}
