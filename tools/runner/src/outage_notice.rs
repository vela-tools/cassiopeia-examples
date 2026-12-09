use crate::known_outage::KnownOutage;
use derive_more::Display;
use serde::Serialize;

/// What a run had to say about the outage its example declares, printed in its log and reported to
/// the tracking issue.
///
/// Each one is something a maintainer acts on: an outage that is still being waited out, or a
/// block the descriptor no longer needs.
#[derive(Debug, Display, Serialize)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum OutageNotice<'declared> {
    /// The run failed at the declared stage while the declaration holds, so it passes.
    #[display(
        "a known outage holds until {}, so this failure passes: {}\n    the run failed at the {} stage, as declared: {failure}",
        declared.until,
        declared.reason,
        declared.fails_at
    )]
    Held {
        /// What the descriptor declares.
        declared: &'declared KnownOutage,

        /// The failure the outage explains, as the runner reported it.
        failure: String,
    },

    /// The run passed while the declaration holds: the source is back.
    #[display("the run passed while an outage is declared until {}: the outage is over, and the [known-outage] block can go", declared.until)]
    Over {
        /// What the descriptor declares.
        declared: &'declared KnownOutage,
    },

    /// The run passed after the declaration expired.
    #[display("the run passed, and the outage declared until {} has expired: the [known-outage] block can go", declared.until)]
    Expired {
        /// What the descriptor declares.
        declared: &'declared KnownOutage,
    },
}

#[cfg(test)]
mod tests {
    use crate::{known_outage::KnownOutage, outage_notice::OutageNotice};

    fn declared() -> Option<KnownOutage> {
        toml::from_str("reason = \"the server is down\"\nfails-at = \"run\"\nuntil = \"2027-01-31\"\n").ok()
    }

    #[test]
    fn a_held_outage_reads_as_its_reason_and_the_failure() {
        let printed = declared().map(|declared| {
            OutageNotice::Held {
                declared: &declared,
                failure: "docker exited with 1".to_owned(),
            }
            .to_string()
        });

        assert_eq!(
            printed,
            Some(
                "a known outage holds until 2027-01-31, so this failure passes: the server is down\n    the run failed at the run stage, as declared: docker exited with 1"
                    .to_owned()
            )
        );
    }

    #[test]
    fn an_outage_that_is_over_says_the_block_can_go() {
        let printed = declared().map(|declared| OutageNotice::Over { declared: &declared }.to_string());

        assert!(printed.is_some_and(|printed| printed.contains("the outage is over") && printed.ends_with("block can go")));
    }

    #[test]
    fn an_expired_outage_says_the_block_can_go() {
        let printed = declared().map(|declared| OutageNotice::Expired { declared: &declared }.to_string());

        assert!(printed.is_some_and(|printed| printed.contains("has expired") && printed.ends_with("block can go")));
    }

    #[test]
    fn a_held_outage_is_encoded_with_its_state_its_declaration_and_the_failure() {
        let encoded = declared().and_then(|declared| {
            serde_json::to_string(&OutageNotice::Held {
                declared: &declared,
                failure: "docker exited with 1".to_owned(),
            })
            .ok()
        });

        assert_eq!(
            encoded,
            Some(
                "{\"state\":\"held\",\"declared\":{\"reason\":\"the server is down\",\"fails-at\":\"run\",\"until\":\"2027-01-31\"},\"failure\":\"docker exited with 1\"}"
                    .to_owned()
            )
        );
    }

    #[test]
    fn an_outage_that_is_over_is_encoded_without_a_failure() {
        let encoded = declared().and_then(|declared| serde_json::to_string(&OutageNotice::Over { declared: &declared }).ok());

        assert_eq!(
            encoded,
            Some("{\"state\":\"over\",\"declared\":{\"reason\":\"the server is down\",\"fails-at\":\"run\",\"until\":\"2027-01-31\"}}".to_owned())
        );
    }
}
