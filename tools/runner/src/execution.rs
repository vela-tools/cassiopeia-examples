use crate::{
    broker_stack::{BrokerStack, BrokerStackError},
    cassiopeia_release::CassiopeiaRelease,
    command_line_token::{CommandLineToken, CommandLineTokenError},
    container_image::ContainerImage,
    dataset::{DatasetError, download_all},
    drift::DriftLog,
    host_cache::{HostCache, HostCacheError, HostMount},
    installed_release::{InstalledReleaseError, require_installed},
    listing::ExampleEntry,
    poll_schedule::PollSchedule,
    preparation::Preparation,
    previous_output::{PreviousOutputError, remove_previous_outputs},
    program_name::ProgramName,
    run_stage::RunStage,
    runtime::{Runtime, invocation},
    scheduled_run::{ScheduledRunError, run_bounded},
    verification::{VerificationError, verify_all},
    volatility::combined,
};
use std::{io, process::Command};
use thiserror::Error;

/// The invocation that downloads the Smart Data Models catalog.
const CATALOG_DOWNLOAD: [&str; 2] = ["sdm", "download"];

/// Whether a run downloads its datasets first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatasetPolicy {
    /// Download every dataset the example declares.
    Download,

    /// Use whatever is already on disk.
    Reuse,
}

/// Whether a run checks its output afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputPolicy {
    /// Check the output against the descriptor.
    Verify,

    /// Leave the output unchecked.
    Trust,
}

/// What Cassiopeia is invoked for, which decides what its failure is reported as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    /// Downloading the Smart Data Models catalog, which no source of the example takes part in.
    Catalog,

    /// The mapping run the example is about.
    Mapping,
}

/// Downloads an example's datasets, naming each publisher and licence as it goes.
pub fn fetch(entry: &ExampleEntry) -> Result<(), ExecutionError> {
    println!("==> {}: fetching the dataset", entry.name);

    for dataset in &entry.descriptor.datasets {
        let records = match dataset.records {
            Some(records) => format!(", {records} records"),
            None => String::new(),
        };
        println!(
            "    {} from {} ({}, {}){records}",
            dataset.file.display(),
            dataset.source,
            dataset.license,
            dataset.volatility
        );
    }

    download_all(&entry.name, &entry.directory, &entry.descriptor.datasets).map_err(ExecutionError::Dataset)
}

/// Fetches, runs, and verifies one example.
///
/// Answers with whatever drifted rather than taking a sink for it, so the caller decides what a
/// live source having moved is worth.
pub fn run(
    entry: &ExampleEntry,
    runtime: Runtime,
    release: &CassiopeiaRelease,
    image: &ContainerImage,
    datasets: DatasetPolicy,
    outputs: OutputPolicy,
) -> Result<DriftLog, ExecutionError> {
    // Checked before anything is downloaded, so a wrong binary costs nothing to find out about.
    match runtime {
        Runtime::Native => require_installed(release)?,
        Runtime::Docker | Runtime::Podman => (),
    }

    match datasets {
        DatasetPolicy::Download => fetch(entry)?,
        DatasetPolicy::Reuse => (),
    }

    for step in &entry.descriptor.preparation {
        prepare_dataset(entry, step)?;
    }

    let mounts = host_mounts(entry, runtime)?;

    // The stack is bound before the run so that it is dropped after it, taking the broker down
    // whether the mapping succeeded or failed.
    let _stack = start_broker(entry, runtime)?;

    if entry.descriptor.requirements.smart_data_models {
        println!("==> {}: downloading the Smart Data Models catalog", entry.name);
        execute(entry, runtime, &catalog_arguments()?, &mounts, image, Purpose::Catalog)?;
    }

    remove_previous_outputs(&entry.directory, &entry.descriptor.outputs)?;

    println!("==> {}: running ({runtime})", entry.name);
    match entry.descriptor.schedule {
        Some(schedule) => execute_scheduled(entry, runtime, &mounts, image, schedule)?,
        None => execute(entry, runtime, &entry.descriptor.run.args, &mounts, image, Purpose::Mapping)?,
    }

    let drift = match outputs {
        OutputPolicy::Verify => {
            println!("==> {}: verifying the output", entry.name);
            verify(entry)?
        }
        OutputPolicy::Trust => DriftLog::default(),
    };

    println!("==> {}: done", entry.name);

    Ok(drift)
}

/// Brings up the broker an example delivers to, when it declares one.
fn start_broker(entry: &ExampleEntry, runtime: Runtime) -> Result<Option<BrokerStack>, ExecutionError> {
    match &entry.descriptor.context_broker {
        Some(broker) => {
            let stack = BrokerStack::up(runtime.compose_engine(), &entry.directory, &entry.directory.join(&broker.compose), &broker.url)?;

            Ok(Some(stack))
        }
        None => Ok(None),
    }
}

/// Checks what the run produced against what the example claims about it.
///
/// Public so that checking an existing `out/` reads the descriptor the same way a whole run does,
/// rather than working out an example's volatility and broker a second time.
pub fn verify(entry: &ExampleEntry) -> Result<DriftLog, ExecutionError> {
    let volatility = combined(entry.descriptor.datasets.iter().map(|dataset| &dataset.volatility));

    verify_all(
        &entry.directory,
        &entry.name,
        &entry.descriptor.outputs,
        volatility,
        entry.descriptor.context_broker.as_ref(),
    )
    .map_err(ExecutionError::Verification)
}

/// Runs one preparation step in the example directory.
fn prepare_dataset(entry: &ExampleEntry, step: &Preparation) -> Result<(), ExecutionError> {
    println!("==> {}: {}", entry.name, step.description);

    let status = Command::new(ProgramName::Sh.to_string())
        .arg("-c")
        .arg(step.command.as_str())
        .current_dir(&entry.directory)
        .status()
        .map_err(|source| ExecutionError::NotExecutable {
            program: ProgramName::Sh,
            source,
        })?;

    if status.success() {
        Ok(())
    } else {
        Err(ExecutionError::PreparationFailed {
            // The failure outlives the descriptor it is raised from, so it owns the description.
            description: step.description.clone(),
            code: status.code(),
        })
    }
}

/// The host folders a container run mounts, each created if it is not there yet.
///
/// A native run keeps the catalog and its cursors in Cassiopeia's own folders, so it needs none.
fn host_mounts(entry: &ExampleEntry, runtime: Runtime) -> Result<Vec<HostMount>, ExecutionError> {
    match runtime {
        Runtime::Native => Ok(Vec::new()),
        Runtime::Docker | Runtime::Podman => Ok(entry
            .descriptor
            .requirements
            .host_caches()
            .map(HostCache::prepare)
            .collect::<Result<Vec<HostMount>, HostCacheError>>()?),
    }
}

/// The catalog download as command-line tokens.
fn catalog_arguments() -> Result<Vec<CommandLineToken>, CommandLineTokenError> {
    CATALOG_DOWNLOAD.into_iter().map(|token| CommandLineToken::try_from(token.to_owned())).collect()
}

/// Invokes Cassiopeia in the example directory, under whichever runtime was asked for.
fn execute(
    entry: &ExampleEntry,
    runtime: Runtime,
    arguments: &[CommandLineToken],
    mounts: &[HostMount],
    image: &ContainerImage,
    purpose: Purpose,
) -> Result<(), ExecutionError> {
    let invocation = invocation(
        runtime,
        &entry.directory,
        arguments,
        mounts,
        &entry.descriptor.requirements.environment,
        entry.descriptor.network(),
        image,
    );

    let status = Command::new(invocation.program.to_string())
        .args(&invocation.arguments)
        .current_dir(&entry.directory)
        .status()
        .map_err(|source| ExecutionError::NotExecutable {
            program: invocation.program,
            source,
        })?;

    let program = invocation.program;
    let code = status.code();

    match (status.success(), purpose) {
        (true, Purpose::Catalog | Purpose::Mapping) => Ok(()),
        (false, Purpose::Catalog) => Err(ExecutionError::CatalogFailed { program, code }),
        (false, Purpose::Mapping) => Err(ExecutionError::RunFailed { program, code }),
    }
}

/// Invokes a mapping that keeps polling, and stops it once its cycles have had time to happen.
fn execute_scheduled(
    entry: &ExampleEntry,
    runtime: Runtime,
    mounts: &[HostMount],
    image: &ContainerImage,
    schedule: PollSchedule,
) -> Result<(), ExecutionError> {
    let invocation = invocation(
        runtime,
        &entry.directory,
        &entry.descriptor.run.args,
        mounts,
        &entry.descriptor.requirements.environment,
        entry.descriptor.network(),
        image,
    );

    println!("    polling {} times every {}, then interrupting the run", schedule.cycles, schedule.interval);

    run_bounded(&invocation, &entry.directory, schedule).map_err(ExecutionError::Scheduled)
}

/// Why an example could not be run.
#[derive(Debug, Error)]
pub enum ExecutionError {
    /// A dataset could not be fetched.
    #[error(transparent)]
    Dataset(#[from] DatasetError),

    /// The output did not match the descriptor.
    #[error(transparent)]
    Verification(#[from] VerificationError),

    /// A host folder a container run mounts could not be placed.
    #[error(transparent)]
    HostCache(#[from] HostCacheError),

    /// An earlier run's output could not be cleared before this run.
    #[error(transparent)]
    PreviousOutput(#[from] PreviousOutputError),

    /// The Cassiopeia on the `PATH` is not the pinned release.
    #[error(transparent)]
    InstalledRelease(#[from] InstalledReleaseError),

    /// The broker the example delivers to could not be started.
    #[error(transparent)]
    Broker(#[from] BrokerStackError),

    /// The scheduled run could not be bounded.
    #[error(transparent)]
    Scheduled(#[from] ScheduledRunError),

    /// The catalog invocation could not be built.
    #[error(transparent)]
    Token(#[from] CommandLineTokenError),

    /// A preparation step failed.
    #[error("the preparation step \"{description}\" exited with {}", match code { Some(code) => code.to_string(), None => "a signal".to_owned() })]
    PreparationFailed {
        /// What the step was for.
        description: String,

        /// Its exit code, when it had one.
        code: Option<i32>,
    },

    /// Cassiopeia, Docker, Podman, or the shell is not installed.
    #[error("cannot execute {program}: {source}")]
    NotExecutable {
        /// The program that was invoked.
        program: ProgramName,

        /// The underlying failure.
        source: io::Error,
    },

    /// The Smart Data Models catalog could not be downloaded.
    #[error("the Smart Data Models catalog download failed: {program} exited with {}", match code { Some(code) => code.to_string(), None => "a signal".to_owned() })]
    CatalogFailed {
        /// The program that was invoked.
        program: ProgramName,

        /// Its exit code, when it had one.
        code: Option<i32>,
    },

    /// The run itself failed.
    #[error("{program} exited with {}", match code { Some(code) => code.to_string(), None => "a signal".to_owned() })]
    RunFailed {
        /// The program that was invoked.
        program: ProgramName,

        /// Its exit code, when it had one.
        code: Option<i32>,
    },
}

impl ExecutionError {
    /// The stage of the run the failure belongs to, when it is one a source can cause.
    ///
    /// The catalog download has a failure of its own for this: it goes through the same invocation
    /// as the mapping, and a declared outage of the mapping's source must never cover it.
    pub const fn stage(&self) -> Option<RunStage> {
        match self {
            ExecutionError::Dataset(failure) => failure.stage(),
            ExecutionError::Scheduled(failure) => failure.stage(),
            ExecutionError::RunFailed { .. } => Some(RunStage::Run),
            ExecutionError::Verification(_) => Some(RunStage::Verify),
            ExecutionError::HostCache(_)
            | ExecutionError::PreviousOutput(_)
            | ExecutionError::InstalledRelease(_)
            | ExecutionError::Broker(_)
            | ExecutionError::Token(_)
            | ExecutionError::PreparationFailed { .. }
            | ExecutionError::NotExecutable { .. }
            | ExecutionError::CatalogFailed { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        assertion_target::AssertionTarget,
        broker_stack::BrokerStackError,
        cassiopeia_release::CassiopeiaRelease,
        command_line_token::CommandLineTokenError,
        container_image::ContainerImage,
        dataset::DatasetError,
        descriptor::Descriptor,
        example_name::ExampleName,
        execution::{DatasetPolicy, ExecutionError, OutputPolicy, catalog_arguments, run},
        host_cache::{HostCache, HostCacheError},
        installed_release::InstalledReleaseError,
        listing::ExampleEntry,
        previous_output::PreviousOutputError,
        program_name::ProgramName,
        run_stage::RunStage,
        runtime::Runtime,
        scheduled_run::ScheduledRunError,
        verification::VerificationError,
    };
    use semver::Version;
    use std::{io, path::PathBuf};
    use tempfile::TempDir;

    /// An example whose preparation step fails before anything is invoked.
    const FAILING_PREPARATION: &str = r#"
[example]
title = "t"
label = "l"
summary = "s"
formats = ["csv"]
models = ["City"]

[[preparation]]
description = "a step that cannot succeed"
command = "exit 4"

[run]
args = ["map"]
"#;

    fn entry(directory: &TempDir, descriptor: &str) -> Option<ExampleEntry> {
        let name = ExampleName::try_from("01-a-example".to_owned()).ok()?;
        let descriptor: Descriptor = toml::from_str(descriptor).ok()?;

        Some(ExampleEntry {
            name,
            directory: directory.path().to_path_buf(),
            descriptor,
        })
    }

    // A container run, because a native one first asks the host's cassiopeia for its release, and
    // the host running the tests need not have one.
    #[test]
    fn a_preparation_step_that_fails_stops_the_run_with_its_exit_code() {
        let release = CassiopeiaRelease::from(Version::new(1, 0, 0));
        let image = ContainerImage::release(&release);
        let directory = TempDir::new().ok();
        let outcome = directory
            .as_ref()
            .and_then(|directory| entry(directory, FAILING_PREPARATION))
            .map(|entry| run(&entry, Runtime::Docker, &release, &image, DatasetPolicy::Reuse, OutputPolicy::Trust));

        assert!(outcome.is_some_and(|outcome| matches!(outcome, Err(ExecutionError::PreparationFailed { code: Some(4), .. }))));
    }

    #[test]
    fn the_catalog_is_downloaded_by_the_sdm_subcommand() {
        let arguments = catalog_arguments();

        assert_eq!(
            arguments
                .map(|arguments| arguments.iter().map(|token| token.as_str().to_owned()).collect::<Vec<String>>())
                .ok(),
            Some(vec!["sdm".to_owned(), "download".to_owned()])
        );
    }

    #[test]
    fn a_dataset_the_publisher_did_not_serve_fails_at_the_fetch_stage() {
        let failure = ExecutionError::Dataset(DatasetError::CommandFailed {
            file: PathBuf::from("data/amenities.csv"),
            code: Some(22),
        });

        assert_eq!(failure.stage(), Some(RunStage::Fetch));
    }

    #[test]
    fn a_mapping_run_that_exits_non_zero_fails_at_the_run_stage() {
        let failure = ExecutionError::RunFailed {
            program: ProgramName::Docker,
            code: Some(1),
        };

        assert_eq!(failure.stage(), Some(RunStage::Run));
    }

    #[test]
    fn a_scheduled_run_that_stops_badly_fails_at_the_run_stage() {
        let failure = ExecutionError::Scheduled(ScheduledRunError::StoppedBadly {
            program: ProgramName::Docker,
            code: 1,
        });

        assert_eq!(failure.stage(), Some(RunStage::Run));
    }

    #[test]
    fn an_output_check_that_fails_fails_at_the_verify_stage() {
        let failure = ExecutionError::Verification(VerificationError::TooFewEntities {
            target: AssertionTarget::File(PathBuf::from("out/WaterObserved.jsonld")),
            fewest: 110,
            found: 3,
        });

        assert_eq!(failure.stage(), Some(RunStage::Verify));
    }

    #[test]
    fn every_failure_outside_fetch_run_and_verify_has_no_stage() {
        let outside = [
            ExecutionError::CatalogFailed {
                program: ProgramName::Docker,
                code: Some(1),
            },
            ExecutionError::HostCache(HostCacheError::Homeless { cache: HostCache::Cursors }),
            ExecutionError::PreviousOutput(PreviousOutputError::Unremovable {
                path: PathBuf::from("out/WaterObserved.jsonld"),
                source: io::Error::other("busy"),
            }),
            ExecutionError::InstalledRelease(InstalledReleaseError::VersionFailed { code: Some(1) }),
            ExecutionError::Broker(BrokerStackError::ComposeFailed {
                compose: PathBuf::from("docker-compose.yaml"),
                code: Some(1),
            }),
            ExecutionError::Token(CommandLineTokenError::Empty),
            ExecutionError::PreparationFailed {
                description: "unzipping the archive".to_owned(),
                code: Some(1),
            },
            ExecutionError::NotExecutable {
                program: ProgramName::Sh,
                source: io::Error::other("not found"),
            },
            ExecutionError::Dataset(DatasetError::NoShell {
                source: io::Error::other("not found"),
            }),
            ExecutionError::Scheduled(ScheduledRunError::NotExecutable {
                program: ProgramName::Docker,
                source: io::Error::other("not found"),
            }),
        ];

        assert!(outside.iter().all(|failure| failure.stage().is_none()));
    }
}
