//! Weekend 1 CLI: analyse a posting file and print the verdict as JSON.
//!
//! Usage:
//!     cargo run -- examples/01-485-accepted.txt
//!     cat posting.txt | cargo run -- -
//!     cargo run -- posting.txt --thai-citizen yes|no|unknown

use std::env;
use std::io::Read;
use std::process::ExitCode;

use eligibility_checker::extraction::extract_baseline;
use eligibility_checker::{assess, Profile};

fn today_iso() -> String {
    // No date crate in Weekend 1: derive from the system clock.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    // Civil-from-days algorithm (Howard Hinnant), public domain maths.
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

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut posting_path: Option<String> = None;
    let mut thai_citizen: Option<bool> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--thai-citizen" => {
                i += 1;
                thai_citizen = match args.get(i).map(|s| s.as_str()) {
                    Some("yes") => Some(true),
                    Some("no") => Some(false),
                    _ => None,
                };
            }
            other => posting_path = Some(other.to_string()),
        }
        i += 1;
    }

    let Some(path) = posting_path else {
        eprintln!("usage: eligibility-checker <posting.txt | -> [--thai-citizen yes|no|unknown]");
        return ExitCode::FAILURE;
    };

    let text = if path == "-" {
        let mut buf = String::new();
        if std::io::stdin().read_to_string(&mut buf).is_err() {
            eprintln!("failed to read posting from stdin");
            return ExitCode::FAILURE;
        }
        buf
    } else {
        match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) => {
                eprintln!("failed to read {path}: {e}");
                return ExitCode::FAILURE;
            }
        }
    };

    let profile = Profile {
        thai_citizen,
        ..Profile::default()
    };
    let assessment = assess(extract_baseline(&text), &profile, &today_iso());
    println!("{}", assessment.to_json());
    ExitCode::SUCCESS
}
