mod assertion_target;
mod broker;
mod broker_stack;
mod cassiopeia_release;
mod cli;
mod command_line;
mod command_line_token;
mod container_image;
mod container_network;
mod context_broker;
mod data_model_name;
mod dataset;
mod descriptor;
mod docs_metadata;
mod drift;
mod drift_report;
mod entity_count;
mod entity_id;
mod environment_variable_name;
mod example;
mod example_index;
mod example_name;
mod example_selector;
mod execution;
mod finding;
mod format_badge;
mod host_cache;
mod installed_release;
mod known_outage;
mod license_identifier;
mod listing;
mod outage_notice;
mod outage_reason;
mod output;
mod page;
mod poll_interval;
mod poll_schedule;
mod preparation;
mod previous_output;
mod program_name;
mod publisher_name;
mod release_pin;
mod requirements;
mod run;
mod run_stage;
mod runtime;
mod scheduled_run;
mod shell_command;
mod source_format;
mod verdict;
mod verification;
mod volatility;

use crate::{
    cli::{Cli, Task},
    container_image::ContainerImage,
    docs_metadata::render as render_metadata,
    drift::DriftLog,
    drift_report::{DriftReportError, write as write_report},
    example_index::{ExampleIndexError, render as render_index, update},
    example_name::ExampleName,
    execution::{DatasetPolicy, ExecutionError, OutputPolicy, fetch},
    finding::findings,
    listing::{ExampleEntry, ListingError, examples, names, repository_root, resolve, summary},
    outage_notice::OutageNotice,
    page::{PageError, check},
    release_pin::{ReleasePinError, pinned_release},
    verdict::{Gap, Verdict, judge},
    verification::{VerificationError, require_assertions},
};
use clap::Parser;
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use std::{path::Path, process::ExitCode, time::SystemTime};
use thiserror::Error;

fn main() -> ExitCode {
    match dispatch(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("error: {failure}");
            ExitCode::FAILURE
        }
    }
}

/// Carries out one task.
fn dispatch(cli: Cli) -> Result<(), RunnerError> {
    let root = repository_root()?;

    match cli.command {
        Task::List { matrix } => {
            let entries = examples(&root)?;

            if matrix {
                let encoded = serde_json::to_string(&names(&entries)).map_err(RunnerError::Encoding)?;
                println!("{encoded}");
            } else {
                print!("{}", summary(&entries));
            }

            Ok(())
        }

        Task::Fetch { example } => fetch(&resolve(&root, &example)?).map_err(RunnerError::Execution),

        Task::Run {
            example,
            runtime,
            image,
            skip_fetch,
            skip_verify,
            drift_report,
        } => {
            let entry = resolve(&root, &example)?;
            let release = pinned_release(&root)?;
            let image = image.unwrap_or_else(|| ContainerImage::release(&release));
            let datasets = if skip_fetch { DatasetPolicy::Reuse } else { DatasetPolicy::Download };
            let outputs = if skip_verify { OutputPolicy::Trust } else { OutputPolicy::Verify };
            let today = today()?;
            let outcome = execution::run(&entry, runtime, &release, &image, datasets, outputs);

            match judge(outcome, entry.descriptor.known_outage.as_ref(), today) {
                Verdict::Passed { drift, leftover } => report(&entry.name, &drift, leftover.as_ref(), drift_report.as_deref()),
                Verdict::Excused(notice) => excuse(&entry.name, &notice, drift_report.as_deref()),
                Verdict::Failed(failure) => Err(RunnerError::Execution(failure)),
                Verdict::Uncovered { failure, gap } => Err(RunnerError::Uncovered { failure, gap }),
            }
        }

        // A declared outage is for the runs continuous integration repeats, so checking an existing
        // output answers as plainly as it always has.
        Task::Verify { example } => {
            let entry = resolve(&root, &example)?;
            let drift = execution::verify(&entry)?;

            report(&entry.name, &drift, None, None)
        }

        Task::Check { example } => {
            let image = ContainerImage::release(&pinned_release(&root)?);

            match example {
                Some(wanted) => inspect(&resolve(&root, &wanted)?, &image),
                None => inspect_all(&examples(&root)?, &image),
            }
        }

        Task::Index { write } => {
            let entries = examples(&root)?;

            if write {
                update(&root.join("README.md"), &entries).map_err(RunnerError::ExampleIndex)
            } else {
                print!("{}", render_index(&entries));
                Ok(())
            }
        }

        Task::Metadata => {
            let entries = examples(&root)?;
            let encoded = serde_json::to_string_pretty(&render_metadata(&entries)).map_err(RunnerError::Encoding)?;
            println!("{encoded}");

            Ok(())
        }
    }
}

/// Today's date in UTC, the only reading of the clock the runner makes.
///
/// A declared outage's last day is compared with it, and everything that compares takes the date as
/// a value, so a run decides on one day from start to end.
fn today() -> Result<Date, RunnerError> {
    let now = Timestamp::try_from(SystemTime::now()).map_err(RunnerError::Clock)?;

    Ok(TimeZone::UTC.to_datetime(now).date())
}

/// Says what drifted, and a declared outage the run no longer needs, and writes both where
/// continuous integration can collect them.
///
/// Drift never changes the exit code. It is the outcome for an example that still works against a
/// source that has moved, and a run that fails on it is a run nobody reads.
fn report(example: &ExampleName, drift: &DriftLog, leftover: Option<&OutageNotice<'_>>, path: Option<&Path>) -> Result<(), RunnerError> {
    if drift.is_empty() {
        println!("==> nothing has drifted");
    } else {
        println!("==> the run passed, and a live source has moved under it:");
        println!("{drift}");
    }

    if let Some(notice) = leftover {
        println!("==> {example}: {notice}");
    }

    match path {
        Some(path) => write_report(path, &findings(example, drift, leftover)).map_err(RunnerError::DriftReport),
        None => Ok(()),
    }
}

/// Says that a run failed where its example's declared outage says it would, with the failure the
/// outage explains, and writes the notice where continuous integration can collect it.
///
/// The exit code stays zero: the outage is the publisher's, and a matrix that is red for it every
/// week trains a reader to ignore red. The failure is printed in full all the same.
fn excuse(example: &ExampleName, notice: &OutageNotice<'_>, path: Option<&Path>) -> Result<(), RunnerError> {
    println!("==> {example}: {notice}");

    match path {
        Some(path) => write_report(path, &findings(example, &DriftLog::default(), Some(notice))).map_err(RunnerError::DriftReport),
        None => Ok(()),
    }
}

/// Checks every example, and reports everything that is wrong rather than only the first thing.
fn inspect_all(entries: &[ExampleEntry], image: &ContainerImage) -> Result<(), RunnerError> {
    let failures: Vec<RunnerError> = entries.iter().filter_map(|entry| inspect(entry, image).err()).collect();

    if failures.is_empty() {
        Ok(())
    } else {
        Err(RunnerError::SeveralExamples { failures })
    }
}

/// Checks one example's page against the pinned release's image, and the coverage of its assertions.
fn inspect(entry: &ExampleEntry, image: &ContainerImage) -> Result<(), RunnerError> {
    check(&entry.directory, &entry.descriptor, image)?;

    require_assertions(&entry.name, &entry.descriptor.outputs).map_err(RunnerError::Verification)
}

/// Anything that can stop the runner.
#[derive(Debug, Error)]
enum RunnerError {
    /// The examples could not be found or read.
    #[error(transparent)]
    Listing(#[from] ListingError),

    /// The pinned Cassiopeia release could not be read.
    #[error(transparent)]
    ReleasePin(#[from] ReleasePinError),

    /// An example could not be run.
    #[error(transparent)]
    Execution(#[from] ExecutionError),

    /// An example could not be run, and the outage it declares does not cover why.
    #[error("{failure}\n{gap}")]
    Uncovered {
        /// What the run failed with.
        failure: ExecutionError,

        /// Why the declared outage does not cover it.
        gap: Gap,
    },

    /// Today's date could not be read off the system clock.
    #[error("cannot read today's date off the system clock: {0}")]
    Clock(jiff::Error),

    /// The output did not match the descriptor.
    #[error(transparent)]
    Verification(#[from] VerificationError),

    /// A page no longer documents its run.
    #[error(transparent)]
    Page(#[from] PageError),

    /// The README index could not be regenerated.
    #[error(transparent)]
    ExampleIndex(#[from] ExampleIndexError),

    /// The drift a run found could not be written.
    #[error(transparent)]
    DriftReport(#[from] DriftReportError),

    /// Several examples did not check out.
    #[error("{} examples did not check out:\n{}", failures.len(), failures.iter().map(RunnerError::to_string).collect::<Vec<String>>().join("\n"))]
    SeveralExamples {
        /// What each one failed with.
        failures: Vec<RunnerError>,
    },

    /// A JSON document the runner emits could not be encoded.
    #[error("cannot encode JSON output: {0}")]
    Encoding(serde_json::Error),
}

#[cfg(test)]
mod tests {
    use crate::{
        RunnerError,
        cli::{Cli, Task},
        container_image::ContainerImage,
        dispatch,
        example_selector::ExampleSelector,
        inspect,
        listing::{examples, repository_root},
        release_pin::pinned_release,
    };
    use std::str::FromStr;

    fn checking(wanted: &str) -> Option<Result<(), RunnerError>> {
        let example = ExampleSelector::from_str(wanted).ok()?;

        Some(dispatch(Cli {
            command: Task::Check { example: Some(example) },
        }))
    }

    #[test]
    fn the_repository_pins_a_release() {
        let root = repository_root().ok();

        assert!(root.is_some_and(|root| pinned_release(&root).is_ok()));
    }

    #[test]
    fn every_page_documents_the_run_its_descriptor_declares() {
        let root = repository_root().ok();
        let image = root
            .as_deref()
            .and_then(|root| pinned_release(root).ok())
            .map(|release| ContainerImage::release(&release));
        let listed = root.as_deref().and_then(|root| examples(root).ok());

        assert!(matches!((image, listed), (Some(image), Some(entries)) if entries.iter().all(|entry| inspect(entry, &image).is_ok())));
    }

    #[test]
    fn checking_one_example_reports_nothing_when_its_page_matches() {
        assert!(checking("01").is_some_and(|outcome| outcome.is_ok()));
    }

    #[test]
    fn an_example_that_does_not_exist_is_reported() {
        assert!(checking("99").is_some_and(|outcome| matches!(outcome, Err(RunnerError::Listing(_)))));
    }

    #[test]
    fn checking_everything_reports_every_failure_rather_than_the_first() {
        let checked = dispatch(Cli {
            command: Task::Check { example: None },
        });

        assert!(match checked {
            Ok(()) => true,
            Err(RunnerError::SeveralExamples { failures }) => !failures.is_empty(),
            Err(
                RunnerError::Listing(_)
                | RunnerError::ReleasePin(_)
                | RunnerError::Execution(_)
                | RunnerError::Uncovered { .. }
                | RunnerError::Clock(_)
                | RunnerError::Verification(_)
                | RunnerError::Page(_)
                | RunnerError::ExampleIndex(_)
                | RunnerError::DriftReport(_)
                | RunnerError::Encoding(_),
            ) => false,
        });
    }
}
