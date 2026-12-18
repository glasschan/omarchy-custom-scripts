//! Fonts for the window.
//!
//! The interface is in Chinese, and egui's built-in fonts have no CJK
//! glyphs, so real fonts are loaded at run time.
//!
//! The order follows the desktop: the font Omarchy is using right now comes
//! first, so the window looks like the rest of the system, and the bundled
//! Chinese face follows it for the glyphs the first one does not have. On a
//! machine set to JetBrains Mono that means Latin text in JetBrains Mono and
//! Chinese in OPPO Sans.

use std::path::{Path, PathBuf};

use ocs_core::cmd;
use ocs_core::paths;

/// The family name egui knows the loaded faces by.
const FAMILY: &str = "ocs_ui";

/// The bundled faces, most preferred first.
const BUNDLED: [&str; 2] = ["OPPO Sans 4.0.ttf", "MiSansVF.ttf"];

/// System font files to fall back on.
const SYSTEM_HINTS: [&str; 4] = ["notosanscjk", "notoserifcjk", "misans", "opposans"];

/// The font the desktop is using right now.
fn desktop_font() -> Option<PathBuf> {
    // Omarchy knows the font it set everywhere.
    if let Some(family) = cmd::capture("omarchy", &["font", "current"]) {
        let family = family.trim();
        if !family.is_empty() {
            if let Some(path) = resolve_font_file(family) {
                return Some(path);
            }
        }
    }

    // Otherwise the GTK interface font, which is the desktop's GUI face.
    if let Some(current) = cmd::capture(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "font-name"],
    ) {
        let value = current.trim().trim_matches('"').trim_matches('\'');
        // "OPPO Sans 4.0 9" -> "OPPO Sans 4.0"
        let family = match value.rsplit_once(' ') {
            Some((name, size)) if size.chars().all(|c| c.is_ascii_digit()) && !size.is_empty() => {
                name
            }
            _ => value,
        };
        if !family.is_empty() {
            return resolve_font_file(family);
        }
    }

    None
}

/// Ask fontconfig which file provides a family.
///
/// fc-match is not enough: it always answers, and when the family is not
/// installed it answers with whatever fontconfig thinks is close enough.
/// That would put the wrong face in the window without a word. fc-list is
/// the list of what is really there, so a family that is not in it is
/// treated as missing and the next candidate is used instead.
///
/// The format has to end with a newline. fc-list prints one font per line
/// only because of that newline: without it the whole listing comes out as
/// a single line, and a parser that walks the lines finds one font and
/// gives up.
fn resolve_font_file(family: &str) -> Option<PathBuf> {
    let listing = cmd::capture("fc-list", &["--format=%{family}\t%{file}\t%{style}\n"])?;
    let file = find_in_listing(&listing, family)?;
    let path = PathBuf::from(file);
    if path.is_file() {
        Some(path)
    } else {
        None
    }
}

/// Find the file of a family in an fc-list listing.
///
/// The listing has one font per line: the family names, the file and the
/// style, separated by tabs. A font can answer to more than one family, so
/// the first column is a list. The regular face wins over the bold one,
/// because that is the face a window wants.
///
/// This part is pure, so it can be tested without the fonts of the machine.
fn find_in_listing(listing: &str, family: &str) -> Option<String> {
    let wanted = normalize(family);
    if wanted.is_empty() {
        return None;
    }

    let mut fallback = None;
    for line in listing.lines() {
        let mut columns = line.split('\t');
        let (Some(families), Some(file), Some(style)) =
            (columns.next(), columns.next(), columns.next())
        else {
            continue;
        };
        if !families.split(',').any(|name| normalize(name) == wanted) {
            continue;
        }

        let styles: Vec<&str> = style.split(',').map(str::trim).collect();
        if styles.len() == 1 && styles[0].eq_ignore_ascii_case("regular") {
            return Some(file.trim().to_string());
        }
        fallback.get_or_insert_with(|| file.trim().to_string());
    }

    fallback
}

/// Compare font names without the spaces and the dashes, because the same
/// face is written both ways: "JetBrainsMono Nerd Font" and "JetBrains Mono
/// Nerd Font" are the same family.
fn normalize(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Every font file worth loading, in priority order.
fn candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();

    // The face the desktop is using.
    if let Some(path) = desktop_font() {
        paths.push(path);
    }

    // The bundled Chinese faces.
    let bundled = paths::bundled_fonts_dir();
    for name in BUNDLED {
        paths.push(bundled.join(name));
    }

    // Any CJK font the system has.
    for root in ["/usr/share/fonts", "/usr/local/share/fonts"] {
        collect(Path::new(root), &mut paths, 4);
    }

    paths
}

/// Collect font files under a directory, up to a depth.
fn collect(root: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out, depth - 1);
        } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            let lower = name.to_lowercase();
            if (lower.ends_with(".ttf") || lower.ends_with(".otf"))
                && SYSTEM_HINTS.iter().any(|hint| lower.contains(hint))
            {
                out.push(path);
            }
        }
    }
}

/// Load the fonts into the context.
pub fn install(ctx: &egui::Context) {
    let mut definitions = egui::FontDefinitions::default();

    let mut faces: Vec<(String, Vec<u8>)> = Vec::new();
    for path in candidates() {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        // The same file can be reached twice; the first copy wins.
        if faces.iter().any(|(existing, _)| existing == name) {
            continue;
        }
        faces.push((name.to_string(), bytes));
        if faces.len() >= 6 {
            break;
        }
    }

    if faces.is_empty() {
        return;
    }

    // The faces are in priority order; egui picks the first one that has the
    // glyph, so the desktop font leads and the Chinese face follows it.
    let mut chain: Vec<String> = Vec::new();
    for (index, (_, bytes)) in faces.iter().enumerate() {
        let key = format!("{FAMILY}_{index}");
        let data = egui::FontData::from_owned(bytes.clone());
        definitions.font_data.insert(key.clone(), data.into());
        chain.push(key);
    }

    // egui's own icon and emoji faces stay behind them, so a symbol that no
    // real font has still shows up.
    for name in ["egui-icons", "NotoEmoji-Regular", "emoji-icon-font"] {
        if definitions.font_data.contains_key(name) {
            chain.push(name.to_string());
        }
    }

    // The families are replaced, not appended to. egui's built-in faces
    // (Ubuntu-Light, Hack) come first in the default list and egui takes the
    // first face that has the glyph, so appending would leave every Latin
    // letter in the built-in font and the desktop font would never be used.
    definitions
        .families
        .insert(egui::FontFamily::Proportional, chain.clone());
    definitions
        .families
        .insert(egui::FontFamily::Monospace, chain);

    ctx.set_fonts(definitions);
}

#[cfg(test)]
mod tests {
    use super::{desktop_font, find_in_listing};

    /// A listing in the shape fc-list prints: one font per line, family names
    /// first, then the file, then the style.
    const LISTING: &str = concat!(
        "Noto Serif Tamil ExtraCondensed\t/usr/share/fonts/noto/NotoSerifTamil.ttf\tRegular\n",
        "JetBrainsMono Nerd Font,JetBrainsMono NF\t/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Bold.ttf\tBold\n",
        "JetBrainsMono Nerd Font,JetBrainsMono NF\t/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf\tRegular\n",
        "OPPO Sans 4.0\t/usr/share/fonts/OPPO Sans 4.0.ttf\tRegular\n",
    );

    #[test]
    fn the_regular_face_wins_over_the_bold_one() {
        let file = find_in_listing(LISTING, "JetBrainsMono Nerd Font").unwrap();
        assert!(
            file.ends_with("JetBrainsMonoNerdFont-Regular.ttf"),
            "{file}"
        );
    }

    /// The family may be written with a space, and the font may answer to
    /// more than one name.
    #[test]
    fn the_family_is_matched_ignoring_spaces_and_case() {
        let file = find_in_listing(LISTING, "jetbrains mono nerd font").unwrap();
        assert!(
            file.ends_with("JetBrainsMonoNerdFont-Regular.ttf"),
            "{file}"
        );
    }

    #[test]
    fn a_family_that_is_not_installed_is_not_found() {
        assert!(find_in_listing(LISTING, "This Font Does Not Exist").is_none());
    }

    /// fc-list prints one font per line only because the format ends with a
    /// newline. Without it the whole listing is a single line, and a parser
    /// that walks the lines finds one font and gives up. That bug put the
    /// wrong face in the window without a word, so it is pinned here.
    #[test]
    fn a_listing_without_newlines_is_not_misread_as_one_font() {
        let squashed = LISTING.replace('\n', "");
        assert!(find_in_listing(&squashed, "JetBrainsMono Nerd Font").is_none());
        assert!(find_in_listing(LISTING, "JetBrainsMono Nerd Font").is_some());
    }

    /// The listing the window really reads has to have one font per line.
    /// This is the check that would have caught the bug above on the machine
    /// it happened on, instead of a screenshot nobody compared.
    #[test]
    fn the_real_font_listing_has_one_font_per_line() {
        let listing =
            ocs_core::cmd::capture("fc-list", &["--format=%{family}\t%{file}\t%{style}\n"])
                .expect("fc-list has to be there");

        let lines: Vec<&str> = listing.lines().collect();
        assert!(
            lines.len() > 1,
            "fc-list printed {} line(s): the format has to end with a newline",
            lines.len()
        );
        for line in lines.iter().take(20) {
            assert_eq!(
                line.split('\t').count(),
                3,
                "every line has to hold the families, the file and the style: {line:?}"
            );
        }
    }

    /// The font the desktop uses has to be found, or the window falls back to
    /// the interface font and stops looking like the rest of the system.
    #[test]
    fn the_desktop_font_is_found() {
        let Some(family) = ocs_core::cmd::capture("omarchy", &["font", "current"]) else {
            // No Omarchy on this machine: nothing to check.
            return;
        };
        let family = family.trim().to_string();
        if family.is_empty() {
            return;
        }

        let Some(path) = desktop_font() else {
            panic!("the desktop font {family:?} was not found");
        };
        assert!(
            path.is_file(),
            "the desktop font {family:?} resolved to {path:?}, which is not a file"
        );
    }
}
