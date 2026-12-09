use crate::{outage_reason::OutageReason, run_stage::RunStage};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// An author's declaration that an example's source is down, where the run fails because of it, and
/// until when that is expected.
///
/// Cassiopeia exits non-zero for any fatal error and has no status of its own for a source that is
/// unavailable, so the runner cannot tell an outage from a defect by itself. The author can, the
/// same way they know whether a dataset is `live`, and says so here. The declaration expires, so a
/// source that never comes back turns the run red again instead of hiding forever.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct KnownOutage {
    /// What the publisher's server does, the same fact the page's warning box states.
    pub reason: OutageReason,

    /// The stage the outage makes the run fail at.
    pub fails_at: RunStage,

    /// The last day the declaration holds, inclusive, as a date in UTC.
    pub until: Date,
}

/// Whether a declaration still holds on a given day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// The day is the declared last day or earlier.
    Held,

    /// The day is after the declared last day.
    Expired,
}

impl KnownOutage {
    /// Whether the declaration holds on `today`, a date in UTC.
    ///
    /// Takes the day rather than reading the clock, so the answer for any given day can be checked.
    pub fn standing(&self, today: Date) -> Standing {
        if today <= self.until { Standing::Held } else { Standing::Expired }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        known_outage::{KnownOutage, Standing},
        run_stage::RunStage,
    };
    use jiff::civil::date;

    const BLOCK: &str = "reason = \"the server redirects every request to a maintenance notice\"\nfails-at = \"run\"\nuntil = \"2027-01-31\"\n";

    fn read(text: &str) -> Option<KnownOutage> {
        toml::from_str(text).ok()
    }

    #[test]
    fn a_block_is_read_with_its_three_keys() {
        assert_eq!(
            read(BLOCK).map(|outage| (outage.reason.to_string(), outage.fails_at, outage.until)),
            Some((
                "the server redirects every request to a maintenance notice".to_owned(),
                RunStage::Run,
                date(2027, 1, 31)
            ))
        );
    }

    #[test]
    fn a_block_without_its_reason_is_rejected() {
        assert_eq!(read("fails-at = \"run\"\nuntil = \"2027-01-31\"\n"), None);
    }

    #[test]
    fn a_block_without_its_stage_is_rejected() {
        assert_eq!(read("reason = \"down\"\nuntil = \"2027-01-31\"\n"), None);
    }

    #[test]
    fn a_block_without_its_last_day_is_rejected() {
        assert_eq!(read("reason = \"down\"\nfails-at = \"run\"\n"), None);
    }

    #[test]
    fn a_block_with_an_unknown_key_is_rejected() {
        assert_eq!(read(&format!("{BLOCK}since = \"2026-12-08\"\n")), None);
    }

    #[test]
    fn a_stage_outside_fetch_run_and_verify_is_rejected() {
        assert_eq!(read("reason = \"down\"\nfails-at = \"prepare\"\nuntil = \"2027-01-31\"\n"), None);
    }

    #[test]
    fn a_last_day_that_is_not_a_date_is_rejected() {
        assert_eq!(read("reason = \"down\"\nfails-at = \"run\"\nuntil = \"2027-02-30\"\n"), None);
        assert_eq!(read("reason = \"down\"\nfails-at = \"run\"\nuntil = \"end of January\"\n"), None);
    }

    #[test]
    fn a_declaration_holds_on_its_last_day() {
        assert_eq!(read(BLOCK).map(|outage| outage.standing(date(2027, 1, 31))), Some(Standing::Held));
    }

    #[test]
    fn a_declaration_holds_before_its_last_day() {
        assert_eq!(read(BLOCK).map(|outage| outage.standing(date(2026, 12, 9))), Some(Standing::Held));
    }

    #[test]
    fn a_declaration_has_expired_the_day_after_its_last_day() {
        assert_eq!(read(BLOCK).map(|outage| outage.standing(date(2027, 2, 1))), Some(Standing::Expired));
    }

    #[test]
    fn a_declaration_is_encoded_with_the_keys_it_is_read_by() {
        let encoded = read(BLOCK).and_then(|outage| serde_json::to_string(&outage).ok());

        assert_eq!(
            encoded,
            Some("{\"reason\":\"the server redirects every request to a maintenance notice\",\"fails-at\":\"run\",\"until\":\"2027-01-31\"}".to_owned())
        );
    }
}
