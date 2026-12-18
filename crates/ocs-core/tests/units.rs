//! Unit tests for the parts that are pure functions.
//!
//! The behaviour that touches the disk is covered end to end by test-e2e.sh,
//! which runs the real binary in a sandboxed HOME.

use std::path::PathBuf;

use ocs_core::fonts;
use ocs_core::marker::{strip_block, StripOutcome};
use ocs_core::modules;
use ocs_core::snapshot::{restore_original, snapshot_original};

/// A directory that removes itself when the test ends.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!(
            "ocs-unit-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        TempDir(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const BEGIN: &str = "-- BEGIN block (test)";
const END: &str = "-- END block (test)";

#[test]
fn strip_block_removes_only_the_block() {
    let dir = TempDir::new("strip");
    let file = dir.path().join("config.lua");
    let content = "user line one
\n-- BEGIN block (test)\nbody\n-- END block (test)\nuser line two\n";
    std::fs::write(&file, content).unwrap();

    let outcome = strip_block(&file, BEGIN, END).unwrap();
    assert_eq!(outcome, StripOutcome::Removed);

    let after = std::fs::read_to_string(&file).unwrap();
    assert_eq!(after, "user line one\nuser line two\n");
}

#[test]
fn strip_block_keeps_content_after_the_block() {
    let dir = TempDir::new("strip-after");
    let file = dir.path().join("config.lua");
    let content = "before\n-- BEGIN block (test)\nbody\n-- END block (test)\nafter\n";
    std::fs::write(&file, content).unwrap();

    strip_block(&file, BEGIN, END).unwrap();

    let after = std::fs::read_to_string(&file).unwrap();
    assert!(after.contains("before"));
    assert!(after.contains("after"));
    assert!(!after.contains("body"));
}

#[test]
fn strip_block_is_a_no_op_without_the_begin_marker() {
    let dir = TempDir::new("strip-none");
    let file = dir.path().join("config.lua");
    let content = "nothing to see here\n";
    std::fs::write(&file, content).unwrap();

    let outcome = strip_block(&file, BEGIN, END).unwrap();
    assert_eq!(outcome, StripOutcome::NotFound);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), content);
}

#[test]
fn strip_block_reports_a_missing_end_marker() {
    let dir = TempDir::new("strip-truncated");
    let file = dir.path().join("config.lua");
    let content = "before\n-- BEGIN block (test)\nbody without an end\n";
    std::fs::write(&file, content).unwrap();

    let outcome = strip_block(&file, BEGIN, END).unwrap();
    assert_eq!(outcome, StripOutcome::Truncated);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "before\n");
}

/// The END marker is matched as a substring, exactly as the bash version
/// matched it with grep -F. A line that contains the marker text therefore
/// ends the block early, and both implementations behave the same way.
#[test]
fn strip_block_ends_at_the_first_line_containing_the_marker() {
    let dir = TempDir::new("strip-inner");
    let file = dir.path().join("config.lua");
    let content = "-- BEGIN block (test)\n-- END block (test) inner\n-- END block (test)\nkeep\n";
    std::fs::write(&file, content).unwrap();

    let outcome = strip_block(&file, BEGIN, END).unwrap();
    assert_eq!(outcome, StripOutcome::Removed);
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "-- END block (test)\nkeep\n"
    );
}

#[test]
fn snapshot_never_overwrites_the_first_one() {
    let dir = TempDir::new("snapshot");
    let state = dir.path().join("state");
    let file = dir.path().join("config");

    std::fs::write(&file, "first\n").unwrap();
    snapshot_original(&state, &file, "config").unwrap();

    // The file changes, but the snapshot must keep the original.
    std::fs::write(&file, "second\n").unwrap();
    snapshot_original(&state, &file, "config").unwrap();

    assert_eq!(
        std::fs::read_to_string(state.join("config")).unwrap(),
        "first\n"
    );
}

#[test]
fn restore_brings_back_the_original_bytes() {
    let dir = TempDir::new("restore");
    let state = dir.path().join("state");
    let file = dir.path().join("config");

    std::fs::write(&file, "original\n").unwrap();
    snapshot_original(&state, &file, "config").unwrap();
    std::fs::write(&file, "changed\n").unwrap();

    restore_original(&state, &file, "config").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "original\n");
}

#[test]
fn restore_removes_a_file_that_did_not_exist() {
    let dir = TempDir::new("restore-absent");
    let state = dir.path().join("state");
    let file = dir.path().join("config");

    snapshot_original(&state, &file, "config").unwrap();
    std::fs::write(&file, "created by the install\n").unwrap();

    restore_original(&state, &file, "config").unwrap();
    assert!(!file.exists(), "a file that was absent must stay absent");
}

#[test]
fn restore_without_a_snapshot_does_not_touch_the_file() {
    let dir = TempDir::new("restore-no-snapshot");
    let state = dir.path().join("state");
    let file = dir.path().join("config");
    std::fs::write(&file, "untouched\n").unwrap();

    restore_original(&state, &file, "config").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "untouched\n");
}

/// Somebody who just installed the toolkit has to be able to read what
/// a module does and what it will change. A module that says nothing is a
/// bug, so it is pinned here.
#[test]
fn every_module_says_what_it_does_and_what_it_changes() {
    for module in modules::MODULES {
        assert!(
            !module.description.trim().is_empty(),
            "{} has no description",
            module.id
        );
        assert!(
            !module.changes.is_empty(),
            "{} does not say what it changes",
            module.id
        );
        for change in module.changes {
            assert!(
                !change.trim().is_empty(),
                "{} has an empty change entry",
                module.id
            );
        }
        assert!(
            !module.title.trim().is_empty(),
            "{} has no title",
            module.id
        );
        assert!(
            !module.category.trim().is_empty(),
            "{} has no category",
            module.id
        );
    }
}

#[test]
fn the_module_names_are_unique() {
    let mut ids: Vec<&str> = modules::MODULES.iter().map(|module| module.id).collect();
    ids.sort_unstable();
    let count = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), count, "two modules share a name");
}

#[test]
fn the_fontconfig_file_points_the_generic_families_at_the_chosen_face() {
    let generated = fonts::fontconfig_config("MiSans VF");

    assert!(generated.contains("<string>MiSans VF</string>"));
    assert!(!generated.contains("$FONT_NAME"));
    assert!(generated.ends_with("</fontconfig>\n"));

    // qual="any" on a generic family hijacks every named family lookup, which
    // is what broke the CJK fallback in Strata.
    for generic in ["sans-serif", "system-ui", "ui-sans-serif", "monospace"] {
        let hijack =
            format!("<test name=\"family\" qual=\"any\"><string>{generic}</string></test>");
        assert!(
            !generated.contains(&hijack),
            "{generic} must not be matched with qual=\"any\""
        );
    }

    // The generic families are matched with qual="first".
    assert!(generated
        .contains("<test name=\"family\" qual=\"first\"><string>sans-serif</string></test>"));
}

/// The window tells the core which family and size it wants. The core
/// has to keep both: if it replaced them with its own defaults, the size
/// slider in the window would do nothing.
#[test]
fn the_size_the_caller_chose_is_kept() {
    let mut options = fonts::Options {
        font_size: "14".to_string(),
        env_font_size: Some("14".to_string()),
        ..Default::default()
    };

    fonts::choose_font_config(&mut options);

    assert_eq!(options.font_size, "14");
}

/// A family the caller named is kept when it is installed. When it is not,
/// the documented fallback takes over: MiSans VF if that is installed, and
/// the system sans when it is not.
#[test]
fn the_family_the_caller_chose_is_kept() {
    let family = "Source Han Sans HK";
    let mut options = fonts::Options {
        font_name: family.to_string(),
        env_font_name: Some(family.to_string()),
        env_font_size: Some("10".to_string()),
        ..Default::default()
    };

    fonts::choose_font_config(&mut options);

    let expected = if fonts::check_font_installed(family) {
        family.to_string()
    } else if fonts::check_font_installed(fonts::DEFAULT_FONT_NAME) {
        fonts::DEFAULT_FONT_NAME.to_string()
    } else {
        String::new()
    };
    assert_eq!(options.font_name, expected);
}

#[test]
fn the_fontconfig_file_is_stable_for_the_same_face() {
    assert_eq!(
        fonts::fontconfig_config("MiSans VF"),
        fonts::fontconfig_config("MiSans VF")
    );
    assert_ne!(
        fonts::fontconfig_config("MiSans VF"),
        fonts::fontconfig_config("OPPO Sans 4.0")
    );
}
