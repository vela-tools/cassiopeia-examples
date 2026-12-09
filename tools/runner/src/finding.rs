use crate::{
    drift::{Drift, DriftLog},
    example_name::ExampleName,
    outage_notice::OutageNotice,
};
use serde::Serialize;

/// One entry of the report a run leaves for continuous integration.
///
/// A drift is encoded exactly as it always was, so a report that holds drift alone reads the same as
/// before outages could be declared. An outage entry is told apart by its `outage` key, which no
/// drift has.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Finding<'run> {
    /// A live source moved under a working example.
    Drift(&'run Drift),

    /// What the run had to say about its example's declared outage.
    Outage {
        /// The example the run belongs to.
        example: &'run ExampleName,

        /// The notice itself.
        outage: &'run OutageNotice<'run>,
    },
}

/// Everything one run reports: its drift, in the order it was found, then its outage notice.
pub fn findings<'run>(example: &'run ExampleName, drift: &'run DriftLog, notice: Option<&'run OutageNotice<'run>>) -> Vec<Finding<'run>> {
    drift
        .into_iter()
        .map(Finding::Drift)
        .chain(notice.map(|outage| Finding::Outage { example, outage }))
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::{
        assertion_target::AssertionTarget,
        drift::{Drift, DriftKind, DriftLog},
        example_name::ExampleName,
        finding::findings,
        known_outage::KnownOutage,
        outage_notice::OutageNotice,
    };
    use std::path::PathBuf;

    fn name() -> Option<ExampleName> {
        ExampleName::try_from("43-sensorthings-latest-read".to_owned()).ok()
    }

    fn declared() -> Option<KnownOutage> {
        toml::from_str("reason = \"the server is down\"\nfails-at = \"run\"\nuntil = \"2027-01-31\"\n").ok()
    }

    #[test]
    fn a_run_with_neither_drift_nor_a_notice_reports_nothing() {
        let reported = name().map(|name| findings(&name, &DriftLog::default(), None).len());

        assert_eq!(reported, Some(0));
    }

    #[test]
    fn an_outage_entry_names_its_example_beside_the_notice() {
        let encoded = name().zip(declared()).and_then(|(name, declared)| {
            let notice = OutageNotice::Over { declared: &declared };

            serde_json::to_string(&findings(&name, &DriftLog::default(), Some(&notice))).ok()
        });

        assert_eq!(
            encoded,
            Some(
                "[{\"example\":\"43-sensorthings-latest-read\",\"outage\":{\"state\":\"over\",\"declared\":{\"reason\":\"the server is down\",\"fails-at\":\"run\",\"until\":\"2027-01-31\"}}}]"
                    .to_owned()
            )
        );
    }

    #[test]
    fn drift_comes_before_the_notice() {
        let encoded = name().zip(declared()).and_then(|(example, declared)| {
            let mut drift = DriftLog::default();
            drift.record(Drift {
                example: name()?,
                target: AssertionTarget::File(PathBuf::from("out/WaterObserved.jsonld")),
                kind: DriftKind::EntityCount { declared: 127, found: 125 },
            });
            let notice = OutageNotice::Expired { declared: &declared };

            serde_json::to_value(findings(&example, &drift, Some(&notice))).ok()
        });

        assert!(encoded.is_some_and(|encoded| encoded[0].get("target").is_some() && encoded[1].get("outage").is_some()));
    }
}
