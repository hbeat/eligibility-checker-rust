//! Data model. Everything an LLM returns must fit `Extraction`; anything
//! off-schema is a visible error, never a silent guess.

use crate::json::{escape, Json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkRights {
    CitizensPrOnly,
    ThaiCitizenshipRequired,
    Visa485Accepted,
    FullWorkingRights,
    ThaiAuthorisationRequired,
    Unclear,
    NotStated,
}

impl WorkRights {
    pub fn as_str(&self) -> &'static str {
        match self {
            WorkRights::CitizensPrOnly => "citizens_pr_only",
            WorkRights::ThaiCitizenshipRequired => "thai_citizenship_required",
            WorkRights::Visa485Accepted => "visa_485_accepted",
            WorkRights::FullWorkingRights => "full_working_rights",
            WorkRights::ThaiAuthorisationRequired => "thai_authorisation_required",
            WorkRights::Unclear => "unclear",
            WorkRights::NotStated => "not_stated",
        }
    }

    pub fn from_str(s: &str) -> Result<Self, String> {
        Ok(match s {
            "citizens_pr_only" => WorkRights::CitizensPrOnly,
            "thai_citizenship_required" => WorkRights::ThaiCitizenshipRequired,
            "visa_485_accepted" => WorkRights::Visa485Accepted,
            "full_working_rights" => WorkRights::FullWorkingRights,
            "thai_authorisation_required" => WorkRights::ThaiAuthorisationRequired,
            "unclear" => WorkRights::Unclear,
            "not_stated" => WorkRights::NotStated,
            other => return Err(format!("invalid work_rights value: {other:?}")),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightsAssessedAt {
    Application,
    Start,
    Unknown,
}

impl RightsAssessedAt {
    pub fn as_str(&self) -> &'static str {
        match self {
            RightsAssessedAt::Application => "application",
            RightsAssessedAt::Start => "start",
            RightsAssessedAt::Unknown => "unknown",
        }
    }

    pub fn from_str(s: &str) -> Result<Self, String> {
        Ok(match s {
            "application" => RightsAssessedAt::Application,
            "start" => RightsAssessedAt::Start,
            "unknown" => RightsAssessedAt::Unknown,
            other => return Err(format!("invalid rights_assessed_at value: {other:?}")),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Apply,
    Verify,
    Skip,
}

impl Verdict {
    pub fn as_str(&self) -> &'static str {
        match self {
            Verdict::Apply => "apply",
            Verdict::Verify => "verify",
            Verdict::Skip => "skip",
        }
    }
}

/// The applicant the verdict is computed for. Defaults are HB's profile.
#[derive(Debug, Clone)]
pub struct Profile {
    pub thai_work_rights: bool,
    pub thai_citizen: Option<bool>, // None = unknown -> citizenship gates become "verify"
    pub au_485_eligible: bool,      // eligible to apply, not yet granted
    pub course_completion: String,  // YYYY-MM
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            thai_work_rights: true,
            thai_citizen: None,
            au_485_eligible: true,
            course_completion: "2027-06".to_string(),
        }
    }
}

/// Structured facts extracted from one posting. Quotes are mandatory
/// evidence: no verdict without the exact wording behind it.
#[derive(Debug, Clone)]
pub struct Extraction {
    pub employer: String,
    pub role_title: String,
    pub country: String, // "AU" | "TH" | "unknown"
    pub work_rights: WorkRights,
    pub work_rights_quote: String,
    pub rights_assessed_at: RightsAssessedAt,
    pub deadline: Option<String>, // YYYY-MM-DD
    pub deadline_quote: String,
    pub intake_start: Option<String>, // YYYY-MM
    pub graduation_completion_by: Option<String>, // YYYY-MM
    pub graduation_quote: String,
    pub required_stack: Vec<String>,
}

impl Default for Extraction {
    fn default() -> Self {
        Extraction {
            employer: String::new(),
            role_title: String::new(),
            country: "unknown".to_string(),
            work_rights: WorkRights::NotStated,
            work_rights_quote: String::new(),
            rights_assessed_at: RightsAssessedAt::Unknown,
            deadline: None,
            deadline_quote: String::new(),
            intake_start: None,
            graduation_completion_by: None,
            graduation_quote: String::new(),
            required_stack: Vec::new(),
        }
    }
}

const KNOWN_FIELDS: &[&str] = &[
    "employer",
    "role_title",
    "country",
    "work_rights",
    "work_rights_quote",
    "rights_assessed_at",
    "deadline",
    "deadline_quote",
    "intake_start",
    "graduation_completion_by",
    "graduation_quote",
    "required_stack",
];

impl Extraction {
    /// Validate an LLM's JSON output. Err on anything off-schema so the
    /// caller can retry once, then fail visibly.
    pub fn from_json(value: &Json) -> Result<Self, String> {
        let obj = match value {
            Json::Object(map) => map,
            _ => return Err("extraction must be a JSON object".to_string()),
        };
        for key in obj.keys() {
            if !KNOWN_FIELDS.contains(&key.as_str()) {
                return Err(format!("unknown field in extraction: {key:?}"));
            }
        }
        let get_str = |key: &str| -> String {
            match obj.get(key) {
                Some(Json::Str(s)) => s.clone(),
                _ => String::new(),
            }
        };
        let get_opt = |key: &str| -> Option<String> {
            match obj.get(key) {
                Some(Json::Str(s)) if !s.is_empty() => Some(s.clone()),
                _ => None,
            }
        };
        let required_stack = match obj.get("required_stack") {
            None | Some(Json::Null) => Vec::new(),
            Some(Json::Array(items)) => {
                let mut stack = Vec::new();
                for item in items {
                    match item {
                        Json::Str(s) => stack.push(s.clone()),
                        _ => return Err("required_stack must be a list of strings".to_string()),
                    }
                }
                stack
            }
            _ => return Err("required_stack must be a list of strings".to_string()),
        };
        Ok(Extraction {
            employer: get_str("employer"),
            role_title: get_str("role_title"),
            country: {
                let c = get_str("country");
                if c.is_empty() { "unknown".to_string() } else { c }
            },
            work_rights: WorkRights::from_str(&{
                let w = get_str("work_rights");
                if w.is_empty() { "not_stated".to_string() } else { w }
            })?,
            work_rights_quote: get_str("work_rights_quote"),
            rights_assessed_at: RightsAssessedAt::from_str(&{
                let r = get_str("rights_assessed_at");
                if r.is_empty() { "unknown".to_string() } else { r }
            })?,
            deadline: get_opt("deadline"),
            deadline_quote: get_str("deadline_quote"),
            intake_start: get_opt("intake_start"),
            graduation_completion_by: get_opt("graduation_completion_by"),
            graduation_quote: get_str("graduation_quote"),
            required_stack,
        })
    }

    pub fn to_json(&self) -> String {
        let opt = |v: &Option<String>| match v {
            Some(s) => format!("\"{}\"", escape(s)),
            None => "null".to_string(),
        };
        let stack: Vec<String> = self
            .required_stack
            .iter()
            .map(|s| format!("\"{}\"", escape(s)))
            .collect();
        format!(
            "{{\n    \"employer\": \"{}\",\n    \"role_title\": \"{}\",\n    \"country\": \"{}\",\n    \"work_rights\": \"{}\",\n    \"work_rights_quote\": \"{}\",\n    \"rights_assessed_at\": \"{}\",\n    \"deadline\": {},\n    \"deadline_quote\": \"{}\",\n    \"intake_start\": {},\n    \"graduation_completion_by\": {},\n    \"graduation_quote\": \"{}\",\n    \"required_stack\": [{}]\n  }}",
            escape(&self.employer),
            escape(&self.role_title),
            escape(&self.country),
            self.work_rights.as_str(),
            escape(&self.work_rights_quote),
            self.rights_assessed_at.as_str(),
            opt(&self.deadline),
            escape(&self.deadline_quote),
            opt(&self.intake_start),
            opt(&self.graduation_completion_by),
            escape(&self.graduation_quote),
            stack.join(", "),
        )
    }
}

#[derive(Debug, Clone)]
pub struct Assessment {
    pub verdict: Verdict,
    pub reasons: Vec<String>,
    pub extraction: Extraction,
}

impl Assessment {
    pub fn to_json(&self) -> String {
        let reasons: Vec<String> = self
            .reasons
            .iter()
            .map(|r| format!("    \"{}\"", escape(r)))
            .collect();
        format!(
            "{{\n  \"verdict\": \"{}\",\n  \"reasons\": [\n{}\n  ],\n  \"extraction\": {}\n}}",
            self.verdict.as_str(),
            reasons.join(",\n"),
            self.extraction.to_json(),
        )
    }
}
