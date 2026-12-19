//! Deterministic verdict rules.
//!
//! Conservative by design: the costly error is a false "apply", so ambiguity
//! resolves to `Verify`, never `Apply`. This tool surfaces wording; it is
//! not immigration advice.

use crate::schema::{Assessment, Extraction, Profile, RightsAssessedAt, Verdict, WorkRights};

/// Phrases that make "full working rights" ambiguous for a 2-year 485 holder.
const AMBIGUOUS_RIGHTS_PHRASES: &[&str] = &["unlimited", "permanent", "ongoing", "indefinite"];

/// `today` is an ISO date (YYYY-MM-DD); ISO dates compare correctly as strings.
pub fn assess(extraction: Extraction, profile: &Profile, today: &str) -> Assessment {
    let mut reasons: Vec<String> = Vec::new();
    let mut verdict = Verdict::Apply;

    macro_rules! downgrade {
        ($to:expr, $reason:expr) => {{
            reasons.push($reason);
            if $to > verdict {
                verdict = $to;
            }
        }};
    }

    // --- Deadline -----------------------------------------------------------
    if let Some(deadline) = &extraction.deadline {
        if !is_iso_date(deadline) {
            downgrade!(
                Verdict::Verify,
                format!("Deadline '{deadline}' could not be parsed; verify it manually.")
            );
        } else if deadline.as_str() < today {
            downgrade!(Verdict::Skip, format!("Deadline {deadline} has passed."));
        } else {
            reasons.push(format!("Deadline {deadline} is still ahead."));
        }
    }

    // --- Graduation window --------------------------------------------------
    if let Some(by) = &extraction.graduation_completion_by {
        if by.as_str() < profile.course_completion.as_str() {
            downgrade!(
                Verdict::Skip,
                format!(
                    "Posting requires completion by {by}, but you complete in {}.",
                    profile.course_completion
                )
            );
        } else {
            reasons.push(format!(
                "Graduation window fits: complete by {by}, you complete {}.",
                profile.course_completion
            ));
        }
    }

    // --- Work rights (exhaustive: adding a variant breaks the build) --------
    let quote = extraction.work_rights_quote.trim();
    let evidence = if quote.is_empty() {
        " No supporting quote was extracted.".to_string()
    } else {
        format!(" Posting says: \"{quote}\"")
    };

    match extraction.work_rights {
        WorkRights::CitizensPrOnly => {
            downgrade!(
                Verdict::Skip,
                format!("Citizens/permanent residents only; a subclass 485 does not qualify.{evidence}")
            );
        }
        WorkRights::ThaiCitizenshipRequired => match profile.thai_citizen {
            Some(true) => reasons.push(format!(
                "Thai citizenship required and your profile meets it.{evidence}"
            )),
            Some(false) => downgrade!(
                Verdict::Skip,
                format!("Thai citizenship required; your profile does not meet it.{evidence}")
            ),
            None => downgrade!(
                Verdict::Verify,
                format!("Thai citizenship required; confirm whether you meet this.{evidence}")
            ),
        },
        WorkRights::Visa485Accepted => {
            if profile.au_485_eligible {
                reasons.push(format!(
                    "Subclass 485 explicitly accepted and you are eligible to apply for one.{evidence}"
                ));
            } else {
                downgrade!(
                    Verdict::Verify,
                    format!("485 accepted, but your profile is not marked 485-eligible.{evidence}")
                );
            }
        }
        WorkRights::ThaiAuthorisationRequired => {
            if profile.thai_work_rights {
                reasons.push(format!(
                    "Current Thai work authorisation required and you have it.{evidence}"
                ));
            } else {
                downgrade!(
                    Verdict::Skip,
                    format!("Current Thai work authorisation required; you do not have it.{evidence}")
                );
            }
        }
        WorkRights::FullWorkingRights => {
            let lowered = quote.to_lowercase();
            if let Some(phrase) = AMBIGUOUS_RIGHTS_PHRASES.iter().find(|p| lowered.contains(**p)) {
                downgrade!(
                    Verdict::Verify,
                    format!(
                        "'Full working rights' wording includes '{phrase}', which may exclude a \
                         2-year 485. Verify with the employer before applying.{evidence}"
                    )
                );
            } else if extraction.rights_assessed_at == RightsAssessedAt::Application
                && profile.au_485_eligible
            {
                downgrade!(
                    Verdict::Verify,
                    format!(
                        "Full working rights appear to be assessed at application time; your 485 \
                         is not granted yet. Verify whether 485-eligibility is enough.{evidence}"
                    )
                );
            } else {
                reasons.push(format!(
                    "Full working rights required; a granted 485 provides these.{evidence}"
                ));
            }
        }
        WorkRights::Unclear => {
            downgrade!(
                Verdict::Verify,
                format!("Work-rights wording is ambiguous; do not guess.{evidence}")
            );
        }
        WorkRights::NotStated => {
            downgrade!(
                Verdict::Verify,
                "Posting does not state work-rights requirements; check the employer's \
                 early-careers page."
                    .to_string()
            );
        }
    }

    if verdict == Verdict::Apply && reasons.is_empty() {
        reasons.push("No eligibility barriers found in the extracted facts.".to_string());
    }

    Assessment {
        verdict,
        reasons,
        extraction,
    }
}

fn is_iso_date(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
}
