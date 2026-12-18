//! Removal of the marker blocks the setup modules append to Hyprland's
//! Lua configuration files.
//!
//! The bash version used sed to delete a line range. This port works on lines
//! directly, so it cannot mis-parse a marker that starts with a dash, and it
//! reports a missing END marker instead of silently truncating the file.

use std::path::Path;

use crate::Result;

/// What happened while removing a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripOutcome {
    /// The BEGIN marker was not there, so nothing changed.
    NotFound,
    /// The block was removed, END marker included.
    Removed,
    /// The END marker was missing, so everything from BEGIN to the end of the
    /// file was removed.
    Truncated,
}

/// Remove the block delimited by begin and end from a file.
///
/// The END marker is mandatory. Without it the whole rest of the file would go,
/// and that is exactly how a user lost settings appended after the block.
pub fn strip_block(file: &Path, begin: &str, end: &str) -> Result<StripOutcome> {
    if !file.exists() {
        return Ok(StripOutcome::NotFound);
    }

    let content = std::fs::read_to_string(file)?;
    let lines: Vec<&str> = content.split('\n').collect();

    let Some(first) = lines.iter().position(|line| line.contains(begin)) else {
        return Ok(StripOutcome::NotFound);
    };

    // The bash version also removed the blank line that separated the block
    // from the user's own content above it.
    let mut cut = first;
    if first > 0 && lines[first - 1].trim().is_empty() {
        cut = first - 1;
    }

    let end_index = lines
        .iter()
        .enumerate()
        .skip(first + 1)
        .find(|(_, line)| line.contains(end))
        .map(|(index, _)| index);

    let (last, outcome) = match end_index {
        Some(index) => (index, StripOutcome::Removed),
        None => (lines.len().saturating_sub(1), StripOutcome::Truncated),
    };

    let mut kept: Vec<&str> = Vec::with_capacity(lines.len());
    kept.extend_from_slice(&lines[..cut]);
    kept.extend_from_slice(&lines[(last + 1).min(lines.len())..]);

    let mut output = kept.join("\n");
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
    crate::write_atomic(file, &output)?;
    Ok(outcome)
}

/// Is the block already present in the file?
pub fn has_block(file: &Path, begin: &str) -> bool {
    match std::fs::read_to_string(file) {
        Ok(content) => content.contains(begin),
        Err(_) => false,
    }
}
