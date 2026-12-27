use std::fs;
use std::path::Path;

#[test]
fn source_has_no_face_saving_or_network_code() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().expect("repo root exists");
    let (checked, findings) =
        openfovea_privacy_check::check_repo(&root).expect("source files can be read");

    assert!(
        checked >= 7,
        "only {checked} files read, the scan is broken"
    );
    let list: String = findings
        .iter()
        .map(|f| format!("\n  {}:{} `{}`: {:?}", f.file, f.line, f.text, f.reason))
        .collect();
    assert!(findings.is_empty(), "not allowed, see PRIVACY.md:{list}");
}

#[test]
fn looks_in_every_folder_except_phone_build_output() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("made-up-repo");
    let bad_rust = "fs::write(a, b);";
    let bad_kotlin = "file.writeBytes(b)";
    for (file, code) in [
        ("crates/a/src/build/x.rs", bad_rust),
        ("phone/src/Main.kt", bad_kotlin),
        ("phone/app/jni/eyes.cpp", "int x;"),
        ("phone/build/Made.java", bad_kotlin),
        ("phone/app/build/Made.kt", bad_kotlin),
        ("phone/.gradle/Made.kt", bad_kotlin),
        ("crates/privacy-check/src/lib.rs", bad_rust),
    ] {
        let path = root.join(file);
        fs::create_dir_all(path.parent().expect("has a folder")).expect("folder is made");
        fs::write(path, code).expect("file is written");
    }

    let (checked, findings) =
        openfovea_privacy_check::check_repo(&root).expect("source files can be read");
    let mut found: Vec<&str> = findings.iter().map(|f| f.file.as_str()).collect();
    found.sort_unstable();
    assert_eq!(
        found,
        [
            "crates/a/src/build/x.rs",
            "phone/app/jni/eyes.cpp",
            "phone/src/Main.kt"
        ]
    );
    assert_eq!(checked, 3);
}

#[test]
fn every_crate_uses_the_shared_lints() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for entry in fs::read_dir(crates).unwrap() {
        let path = entry.unwrap().path().join("Cargo.toml");
        let manifest = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = manifest.lines().collect();
        assert!(
            lines
                .windows(2)
                .any(|pair| pair == ["[lints]", "workspace = true"]),
            "{} needs `workspace = true` under `[lints]`",
            path.display()
        );
    }
}
