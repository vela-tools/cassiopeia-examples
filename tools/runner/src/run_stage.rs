use serde::{Deserialize, Serialize};
use strum::Display;

/// Where in an example's run a failure happened, as far as the source can be what caused it.
///
/// Only these three stages can be named by a declared outage. Every other failure, such as a
/// preparation step, the broker stack, or the binary on the `PATH`, is this repository's or the
/// host's to fix, and no outage of a publisher's server explains it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Display, Deserialize, Serialize)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub enum RunStage {
    /// A dataset could not be downloaded or produced.
    Fetch,

    /// The mapping run failed, scheduled or not.
    Run,

    /// The output did not hold what the descriptor declares.
    Verify,
}

#[cfg(test)]
mod tests {
    use crate::run_stage::RunStage;
    use serde::Deserialize;

    /// The shape a stage is read in, since a bare enum is not a TOML document.
    #[derive(Debug, Deserialize)]
    struct Holder {
        stage: RunStage,
    }

    fn read(text: &str) -> Option<RunStage> {
        toml::from_str(text).ok().map(|holder: Holder| holder.stage)
    }

    #[test]
    fn each_stage_is_read_by_its_kebab_case_name() {
        assert_eq!(read("stage = \"fetch\""), Some(RunStage::Fetch));
        assert_eq!(read("stage = \"run\""), Some(RunStage::Run));
        assert_eq!(read("stage = \"verify\""), Some(RunStage::Verify));
    }

    #[test]
    fn a_stage_outside_the_three_is_rejected() {
        assert_eq!(read("stage = \"prepare\""), None);
    }

    #[test]
    fn a_stage_is_displayed_and_encoded_by_the_name_it_is_read_by() {
        assert_eq!(RunStage::Verify.to_string(), "verify");
        assert_eq!(serde_json::to_string(&RunStage::Fetch).ok(), Some("\"fetch\"".to_owned()));
    }
}
