use crate::{
    container_image::ContainerImage,
    descriptor::Descriptor,
    runtime::{documented_container_command, documented_native_command},
};
use std::{
    fs,
    io,
    path::{Path, PathBuf},
};
use thiserror::Error;

/// The walkthrough every example directory holds.
pub const PAGE_FILE: &str = "example.md";

/// The fence language the runnable commands are written in.
const SHELL_FENCE: &str = "```bash";

/// The fence that closes any block.
const FENCE: &str = "```";

/// The line that opens a warning box, the GitHub alert the documentation site renders too.
const WARNING_BOX: &str = "> [!WARNING]";

/// Checks that a page still documents the run the descriptor declares.
///
/// The page is the path for a reader who has neither the runner nor a Rust toolchain, so it has to
/// carry both forms of the command verbatim. Comparing them here turns drift into a failed check
/// instead of a reader running something that no longer works. The container form names `image`,
/// the pinned release's, so a page cannot point a reader at a release it was not checked against.
///
/// An example that declares a known outage has to say so to its reader before anything else, in a
/// warning box directly under the H1. Only the box's presence is checked, never its text or the
/// declared date, so the check gives the same answer on every day.
pub fn check(directory: &Path, descriptor: &Descriptor, image: &ContainerImage) -> Result<(), PageError> {
    let path = directory.join(PAGE_FILE);

    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(source) => return Err(PageError::Unreadable { path, source }),
    };

    let heading = match text.lines().find_map(|line| line.strip_prefix("# ")) {
        Some(heading) => heading.trim(),
        None => return Err(PageError::NoHeading { path }),
    };

    if heading != descriptor.example.title {
        return Err(PageError::TitleMismatch {
            path,
            heading: heading.to_owned(),
            // The error outlives the descriptor it is raised from, so it owns the title.
            title: descriptor.example.title.clone(),
        });
    }

    if descriptor.known_outage.is_some() && !warns_under_heading(&text) {
        return Err(PageError::NoWarning { path });
    }

    let blocks = shell_blocks(&text);

    for expected in [
        documented_native_command(&descriptor.run),
        documented_container_command(&descriptor.run, &descriptor.requirements, descriptor.network(), image),
    ] {
        if !blocks.iter().any(|block| block.trim() == expected) {
            return Err(PageError::MissingCommand { path, expected });
        }
    }

    Ok(())
}

/// Whether the first line after the page's H1 that is not blank opens a warning box.
fn warns_under_heading(text: &str) -> bool {
    text.lines()
        .skip_while(|line| !line.starts_with("# "))
        .skip(1)
        .find(|line| !line.trim().is_empty())
        .is_some_and(|line| line.trim_end() == WARNING_BOX)
}

/// What a line does to the block being collected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Delimiter {
    /// The line opens a shell block.
    OpensShell,

    /// The line closes whatever block is open.
    Closes,

    /// The line is not a fence.
    None,
}

/// The content of every shell code fence on a page.
fn shell_blocks(text: &str) -> Vec<String> {
    let mut blocks: Vec<String> = Vec::new();
    let mut current: Option<Vec<&str>> = None;

    for line in text.lines() {
        let delimiter = match line.trim_end() {
            SHELL_FENCE => Delimiter::OpensShell,
            FENCE => Delimiter::Closes,
            _text => Delimiter::None,
        };

        match (delimiter, current.take()) {
            (Delimiter::OpensShell, None) => current = Some(Vec::new()),
            (Delimiter::Closes, Some(collected)) => blocks.push(collected.join("\n")),
            // A fence line inside an open block is content: the pages quote fenced markdown.
            (Delimiter::OpensShell | Delimiter::None, Some(mut collected)) => {
                collected.push(line);
                current = Some(collected);
            }
            (Delimiter::Closes | Delimiter::None, None) => (),
        }
    }

    blocks
}

/// Why a page and its descriptor disagree.
#[derive(Debug, Error)]
pub enum PageError {
    /// The page is missing or unreadable.
    #[error("cannot read {path}: {source}")]
    Unreadable {
        /// The page that was looked for.
        path: PathBuf,
        /// The underlying filesystem failure.
        source: io::Error,
    },

    /// The page has no H1.
    #[error("{path} has no H1 heading")]
    NoHeading {
        /// The page in question.
        path: PathBuf,
    },

    /// The page's H1 is not the title the descriptor declares.
    #[error("{path} is titled \"{heading}\", but its descriptor says \"{title}\"")]
    TitleMismatch {
        /// The page in question.
        path: PathBuf,
        /// What the page says.
        heading: String,
        /// What the descriptor says.
        title: String,
    },

    /// The example declares a known outage, and its page does not open with a warning box.
    #[error("{path} declares a known outage, so it has to carry a \"> [!WARNING]\" box directly under its H1")]
    NoWarning {
        /// The page in question.
        path: PathBuf,
    },

    /// The page does not carry a command the descriptor declares.
    #[error("{path} does not document this command:\n\n{expected}\n")]
    MissingCommand {
        /// The page in question.
        path: PathBuf,
        /// The command it should have carried.
        expected: String,
    },
}

#[cfg(test)]
mod tests {
    use crate::{
        cassiopeia_release::CassiopeiaRelease,
        container_image::ContainerImage,
        descriptor::Descriptor,
        page::{PAGE_FILE, PageError, check, shell_blocks},
        runtime::{documented_container_command, documented_native_command},
    };
    use semver::Version;
    use std::fs;
    use tempfile::TempDir;

    /// A descriptor without a known outage.
    const DESCRIPTOR: &str = "[example]\ntitle = \"Reading a server\"\nlabel = \"l\"\nsummary = \"s\"\nformats = [\"sensorthings\"]\nmodels = [\"WaterObserved\"]\n\n[run]\nargs = [\"map\", \"--manifest\", \"manifest.json5\"]\n";

    /// The block that declares one.
    const OUTAGE: &str = "\n[known-outage]\nreason = \"the server is down\"\nfails-at = \"run\"\nuntil = \"2027-01-31\"\n";

    /// The box a page with a declared outage opens with.
    const BOX: &str = "> [!WARNING]\n> The server was down at the time of the release.\n\n";

    /// Checks a page whose top is `top`, followed by the commands the descriptor declares, against
    /// that descriptor.
    fn checked(descriptor: &str, top: &str) -> Option<Result<(), PageError>> {
        let descriptor: Descriptor = toml::from_str(descriptor).ok()?;
        let image = ContainerImage::release(&CassiopeiaRelease::from(Version::new(1, 0, 0)));
        let native = documented_native_command(&descriptor.run);
        let container = documented_container_command(&descriptor.run, &descriptor.requirements, descriptor.network(), &image);
        let page = format!("# Reading a server\n\n{top}Prose.\n\n```bash\n{native}\n```\n\n```bash\n{container}\n```\n");
        let directory = TempDir::new().ok()?;
        fs::write(directory.path().join(PAGE_FILE), page).ok()?;

        Some(check(directory.path(), &descriptor, &image))
    }

    #[test]
    fn a_page_declaring_an_outage_with_a_box_under_its_heading_passes() {
        assert!(checked(&format!("{DESCRIPTOR}{OUTAGE}"), BOX).is_some_and(|outcome| outcome.is_ok()));
    }

    #[test]
    fn a_page_declaring_an_outage_without_a_box_fails() {
        assert!(checked(&format!("{DESCRIPTOR}{OUTAGE}"), "").is_some_and(|outcome| matches!(outcome, Err(PageError::NoWarning { .. }))));
    }

    #[test]
    fn a_page_declaring_an_outage_with_the_box_below_its_first_paragraph_fails() {
        let top = format!("An opening paragraph.\n\n{BOX}");

        assert!(checked(&format!("{DESCRIPTOR}{OUTAGE}"), &top).is_some_and(|outcome| matches!(outcome, Err(PageError::NoWarning { .. }))));
    }

    #[test]
    fn a_page_without_a_declared_outage_needs_no_box() {
        assert!(checked(DESCRIPTOR, "").is_some_and(|outcome| outcome.is_ok()));
    }

    #[test]
    fn a_shell_fence_is_collected_without_its_delimiters() {
        let text = "text\n\n```bash\ncassiopeia map \\\n    --output out\n```\n\nmore text\n";

        assert_eq!(shell_blocks(text), vec!["cassiopeia map \\\n    --output out".to_owned()]);
    }

    #[test]
    fn a_fence_in_another_language_is_ignored() {
        let text = "```json5\n{ version: \"v4\" }\n```\n";

        assert_eq!(shell_blocks(text), [] as [String; 0]);
    }

    #[test]
    fn several_shell_fences_are_collected_in_order() {
        let text = "```bash\nfirst\n```\n\n```bash\nsecond\n```\n";

        assert_eq!(shell_blocks(text), vec!["first".to_owned(), "second".to_owned()]);
    }

    #[test]
    fn a_page_without_any_fence_yields_no_blocks() {
        assert_eq!(shell_blocks("# A page\n\nProse only.\n"), [] as [String; 0]);
    }

    #[test]
    fn an_unclosed_fence_yields_no_block() {
        assert_eq!(shell_blocks("```bash\ncassiopeia map\n"), [] as [String; 0]);
    }
}
