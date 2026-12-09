use crate::finding::Finding;
use std::{
    fs,
    io,
    path::{Path, PathBuf},
};
use thiserror::Error;

/// Writes what a run found to the file `--drift-report` names: the drift of its live sources, and
/// what it had to say about a declared outage.
///
/// The file is written even when the run found nothing: a continuous integration job that merges
/// one report per example has to be able to tell an example that reported nothing from an example
/// whose leg never got far enough to report at all.
pub fn write(path: &Path, findings: &[Finding<'_>]) -> Result<(), DriftReportError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && let Err(source) = fs::create_dir_all(parent)
    {
        return Err(DriftReportError::Unwritable {
            path: parent.to_path_buf(),
            source,
        });
    }

    let encoded = match serde_json::to_string_pretty(findings) {
        Ok(encoded) => encoded,
        Err(source) => return Err(DriftReportError::Encoding { source }),
    };

    fs::write(path, encoded).map_err(|source| DriftReportError::Unwritable {
        path: path.to_path_buf(),
        source,
    })
}

/// Why a drift report could not be written.
#[derive(Debug, Error)]
pub enum DriftReportError {
    /// The report, or the directory it belongs in, could not be written.
    #[error("cannot write the drift report to {path}: {source}")]
    Unwritable {
        /// The path that was written to.
        path: PathBuf,

        /// The underlying filesystem failure.
        source: io::Error,
    },

    /// The findings could not be encoded.
    #[error("cannot encode the drift report: {source}")]
    Encoding {
        /// The failure serde reported.
        source: serde_json::Error,
    },
}

#[cfg(test)]
mod tests {
    use crate::{
        assertion_target::AssertionTarget,
        drift::{Drift, DriftKind, DriftLog},
        drift_report::write,
        example_name::ExampleName,
        finding::findings,
        known_outage::KnownOutage,
        outage_notice::OutageNotice,
    };
    use std::{fs, path::PathBuf};
    use tempfile::TempDir;

    fn name() -> Option<ExampleName> {
        ExampleName::try_from("09-csv-manifest".to_owned()).ok()
    }

    fn log() -> Option<DriftLog> {
        let mut log = DriftLog::default();
        log.record(Drift {
            example: name()?,
            target: AssertionTarget::File(PathBuf::from("out/Airport.json")),
            kind: DriftKind::EntityCount { declared: 7000, found: 7698 },
        });

        Some(log)
    }

    fn declared() -> Option<KnownOutage> {
        toml::from_str("reason = \"the server is down\"\nfails-at = \"run\"\nuntil = \"2027-01-31\"\n").ok()
    }

    /// Writes the findings of one run into a fresh directory, and reads back what was written.
    fn written(drift: &DriftLog, notice: Option<&OutageNotice<'_>>) -> Option<String> {
        let directory = TempDir::new().ok()?;
        let example = name()?;
        let path = directory.path().join("drift.json");
        write(&path, &findings(&example, drift, notice)).ok()?;

        fs::read_to_string(path).ok()
    }

    #[test]
    fn a_report_is_written_as_json_naming_both_figures() {
        let written = log().and_then(|log| written(&log, None));

        assert!(written.is_some_and(|written| written.contains("\"declared\": 7000") && written.contains("\"found\": 7698")));
    }

    #[test]
    fn a_report_with_drift_alone_is_written_exactly_as_the_drift_log_encodes() {
        let compared = log().and_then(|log| Some((written(&log, None)?, serde_json::to_string_pretty(&log).ok()?)));

        assert!(compared.is_some_and(|(written, encoded)| written == encoded));
    }

    #[test]
    fn a_run_that_drifted_nowhere_still_writes_an_empty_report() {
        assert_eq!(written(&DriftLog::default(), None), Some("[]".to_owned()));
    }

    #[test]
    fn a_held_outage_is_written_with_its_failure() {
        let written = declared().and_then(|declared| {
            let notice = OutageNotice::Held {
                declared: &declared,
                failure: "docker exited with 1".to_owned(),
            };

            written(&DriftLog::default(), Some(&notice))
        });

        assert!(written.is_some_and(|written| written.contains("\"state\": \"held\"") && written.contains("\"failure\": \"docker exited with 1\"")));
    }

    #[test]
    fn a_block_that_can_go_is_written_beside_the_drift() {
        let written = log()
            .zip(declared())
            .and_then(|(log, declared)| written(&log, Some(&OutageNotice::Over { declared: &declared })));

        assert!(written.is_some_and(|written| written.contains("\"found\": 7698") && written.contains("\"state\": \"over\"")));
    }

    #[test]
    fn the_directory_a_report_is_written_into_is_created() {
        let directory = TempDir::new().ok();
        let created = directory.as_ref().zip(name()).and_then(|(directory, example)| {
            let path = directory.path().join("reports/09/drift.json");
            write(&path, &findings(&example, &DriftLog::default(), None)).ok()?;

            Some(path.is_file())
        });

        assert_eq!(created, Some(true));
    }
}
