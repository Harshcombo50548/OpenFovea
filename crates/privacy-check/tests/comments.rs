use std::fs;
use std::path::Path;

use openfovea_privacy_check::source_files;

const ALLOWED: &[&str] = &["// SAFETY: ", "// WHY: "];

fn has_forbidden_comment(line: &str) -> bool {
    let is_allowed = ALLOWED.iter().any(|kind| line.trim().starts_with(kind));
    let line = line.replace("\\\"", "");
    let mut outside_strings = line.split('"').step_by(2);
    !is_allowed && outside_strings.any(|code| code.contains("//") || code.contains("/*"))
}

#[test]
fn source_has_no_comments() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = String::new();
    for path in source_files(&root).unwrap() {
        for (index, line) in fs::read_to_string(&path).unwrap().lines().enumerate() {
            if has_forbidden_comment(line) {
                found += &format!("\n  {}:{} {}", path.display(), index + 1, line.trim());
            }
        }
    }
    assert!(found.is_empty(), "see \"Comments\" in AGENTS.md:{found}");
}

#[test]
fn tells_comments_from_code() {
    for comment in [
        "// adds one",
        "    /// Adds one.",
        "//! A module.",
        "let a = 1; // one",
        "/* old */",
        "// safety: lowercase",
        "// WHY:",
    ] {
        assert!(has_forbidden_comment(comment), "{comment}");
    }
    for code in [
        "// SAFETY: the handle outlives the call.",
        "    // WHY: the driver reports the size late.",
        "let url = \"https://example.com\";",
        "let half = a / b;",
        "#[derive(Debug)]",
    ] {
        assert!(!has_forbidden_comment(code), "{code}");
    }
}
