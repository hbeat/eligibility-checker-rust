//! Extraction: LLM prompt + strict JSON parsing, plus a keyword baseline.
//!
//! Weekend 1 ships the baseline so the whole pipeline runs and is testable
//! offline. Its failures on the eval set are the justification for the LLM
//! extractor, and comparing the two is an interview story.

use crate::json;
use crate::schema::{Extraction, RightsAssessedAt, WorkRights};

pub const EXTRACTION_PROMPT: &str = r#"You extract structured facts from a graduate job posting. Return ONLY a JSON
object with exactly these fields:

{
  "employer": string,
  "role_title": string,
  "country": "AU" | "TH" | "unknown",
  "work_rights": "citizens_pr_only" | "thai_citizenship_required" |
                 "visa_485_accepted" | "full_working_rights" |
                 "thai_authorisation_required" | "unclear" | "not_stated",
  "work_rights_quote": string,
  "rights_assessed_at": "application" | "start" | "unknown",
  "deadline": "YYYY-MM-DD" | null,
  "deadline_quote": string,
  "intake_start": "YYYY-MM" | null,
  "graduation_completion_by": "YYYY-MM" | null,
  "graduation_quote": string,
  "required_stack": [string]
}

Rules:
- Quote evidence verbatim from the posting; never paraphrase a quote.
- If work-rights wording is present but ambiguous (e.g. "full, unlimited
  working rights"), use "unclear" unless a visa type is named explicitly.
- If a field is not stated, use null / "" / "not_stated". Do not guess.
- You extract facts only. Do not decide whether the applicant should apply.

Posting:
---
{posting}
---
"#;

pub fn build_prompt(posting_text: &str) -> String {
    EXTRACTION_PROMPT.replace("{posting}", posting_text)
}

/// Parse and validate model output. Err on bad JSON or off-schema fields;
/// the caller retries once, then fails visibly.
pub fn parse_extraction(raw: &str) -> Result<Extraction, String> {
    let mut text = raw.trim();
    if text.starts_with("```") {
        text = text
            .trim_start_matches("```json")
            .trim_start_matches("```")
            .trim_end_matches("```")
            .trim();
    }
    let value = json::parse(text).map_err(|e| format!("model did not return valid JSON: {e}"))?;
    Extraction::from_json(&value)
}

/// `call_model(prompt) -> response`. One retry on invalid output, then Err.
pub fn extract_with_llm<F: FnMut(&str) -> String>(
    posting_text: &str,
    mut call_model: F,
) -> Result<Extraction, String> {
    let prompt = build_prompt(posting_text);
    let mut last_error = String::new();
    for _ in 0..2 {
        match parse_extraction(&call_model(&prompt)) {
            Ok(extraction) => return Ok(extraction),
            Err(e) => last_error = e,
        }
    }
    Err(format!("extraction failed after retry: {last_error}"))
}

// --- Keyword baseline (offline, testable, intentionally naive) --------------

fn sentence_containing(text: &str, byte_index: usize) -> String {
    let start = text[..byte_index].rfind('.').map(|i| i + 1).unwrap_or(0);
    let end = text[byte_index..]
        .find('.')
        .map(|i| byte_index + i)
        .unwrap_or(text.len());
    text[start..end].trim().to_string()
}

fn find_any<'a>(lowered: &str, needles: &[&'a str]) -> Option<usize> {
    needles.iter().filter_map(|n| lowered.find(n)).min()
}

const MONTHS: &[(&str, u32)] = &[
    ("january", 1),
    ("february", 2),
    ("march", 3),
    ("april", 4),
    ("may", 5),
    ("june", 6),
    ("july", 7),
    ("august", 8),
    ("september", 9),
    ("october", 10),
    ("november", 11),
    ("december", 12),
];

/// Looks for "apply by 14 March 2027" style deadlines.
fn extract_deadline(text: &str, lowered: &str) -> Option<(String, String)> {
    for marker in ["apply by", "applications close", "application close", "closing date"] {
        if let Some(idx) = lowered.find(marker) {
            let rest = &text[idx + marker.len()..];
            let words: Vec<&str> = rest.split_whitespace().take(4).collect();
            // Expect: [day] [month] [year] possibly with punctuation.
            let cleaned: Vec<String> = words
                .iter()
                .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string())
                .collect();
            for window in cleaned.windows(3) {
                if let (Ok(day), Ok(year)) = (window[0].parse::<u32>(), window[2].parse::<u32>()) {
                    if let Some((_, month)) = MONTHS
                        .iter()
                        .find(|(name, _)| *name == window[1].to_lowercase())
                    {
                        let quote = sentence_containing(text, idx);
                        return Some((format!("{year:04}-{month:02}-{day:02}"), quote));
                    }
                }
            }
        }
    }
    None
}

pub fn extract_baseline(posting_text: &str) -> Extraction {
    let lowered = posting_text.to_lowercase();
    let mut extraction = Extraction::default();

    // Order matters: most specific categories first.
    let checks: &[(WorkRights, &[&str])] = &[
        (
            WorkRights::Visa485Accepted,
            &["subclass 485", "485 visa", "temporary graduate visa"],
        ),
        (
            WorkRights::ThaiCitizenshipRequired,
            &["thai citizen", "thai citizenship", "thai nationality"],
        ),
        (
            WorkRights::CitizensPrOnly,
            &[
                "citizen or an australian permanent resident",
                "citizen or permanent resident",
                "citizens or permanent residents only",
                "citizen or australian permanent resident",
            ],
        ),
        (
            WorkRights::ThaiAuthorisationRequired,
            &[
                "current work authorisation in thailand",
                "current work authorization in thailand",
                "existing work authorisation",
                "authorised to work in thailand",
                "authorized to work in thailand",
                "no visa sponsorship",
            ],
        ),
        (
            WorkRights::FullWorkingRights,
            &[
                "full working rights",
                "full, unlimited working rights",
                "unlimited working rights",
                "full work rights",
                "unrestricted work",
            ],
        ),
    ];

    for (category, needles) in checks {
        if let Some(idx) = find_any(&lowered, needles) {
            extraction.work_rights = *category;
            extraction.work_rights_quote = sentence_containing(posting_text, idx);
            break;
        }
    }

    if let Some((deadline, quote)) = extract_deadline(posting_text, &lowered) {
        extraction.deadline = Some(deadline);
        extraction.deadline_quote = quote;
    }

    if find_any(&lowered, &["sydney", "melbourne", "brisbane", "australia"]).is_some() {
        extraction.country = "AU".to_string();
    } else if find_any(&lowered, &["bangkok", "thailand"]).is_some() {
        extraction.country = "TH".to_string();
    }

    if find_any(&lowered, &["time of application", "when you apply"]).is_some() {
        extraction.rights_assessed_at = RightsAssessedAt::Application;
    }

    extraction
}
