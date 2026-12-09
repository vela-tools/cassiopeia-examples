use crate::{
    command_line::{group_arguments, render},
    command_line_token::CommandLineToken,
    container_image::ContainerImage,
    container_network::ContainerNetwork,
    environment_variable_name::EnvironmentVariableName,
    host_cache::HostMount,
    program_name::ProgramName,
    requirements::Requirements,
    run::Run,
};
use clap::ValueEnum;
#[cfg(unix)]
use rustix::process::{getgid, getuid};
use std::{ffi::OsString, path::Path};
use strum::Display;

/// Where the example directory is mounted, and the working directory inside the container, so that
/// a relative path means the same thing in a container as it does on the host.
const CONTAINER_WORKDIR: &str = "/data";

/// How Cassiopeia is invoked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum, Display)]
#[strum(serialize_all = "kebab-case")]
pub enum Runtime {
    /// A binary on the host's `PATH`.
    #[default]
    Native,

    /// The pinned release's image, under Docker.
    Docker,

    /// The pinned release's image, under Podman.
    Podman,
}

impl Runtime {
    /// The program a run of this kind invokes.
    pub const fn program(self) -> ProgramName {
        match self {
            Runtime::Native => ProgramName::Cassiopeia,
            Runtime::Docker => ProgramName::Docker,
            Runtime::Podman => ProgramName::Podman,
        }
    }

    /// The engine that brings a broker's compose stack up for a run of this kind.
    ///
    /// A native run has no engine of its own, and the compose file and the pages that use it both
    /// name Docker, so that is what a native run's broker comes up under.
    pub const fn compose_engine(self) -> ProgramName {
        match self {
            Runtime::Native | Runtime::Docker => ProgramName::Docker,
            Runtime::Podman => ProgramName::Podman,
        }
    }
}

/// A program and the arguments to start it with.
///
/// Arguments are `OsString` rather than text because they carry filesystem paths, which no platform
/// guarantees to be valid UTF-8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    /// The program to start.
    pub program: ProgramName,

    /// What to pass it.
    pub arguments: Vec<OsString>,
}

/// The command an example page documents for a host binary.
pub fn documented_native_command(run: &Run) -> String {
    render(&native_lines(run))
}

/// The command an example page documents for Docker.
///
/// Podman differs only in the engine name and in dropping `--user`, which the page states in prose
/// rather than repeating the whole command.
pub fn documented_container_command(run: &Run, requirements: &Requirements, network: ContainerNetwork, image: &ContainerImage) -> String {
    let mut lines = vec!["docker run --rm".to_owned(), "--user \"$(id -u):$(id -g)\"".to_owned()];

    match network {
        ContainerNetwork::Host => lines.push(format!("--network {network}")),
        ContainerNetwork::Isolated => (),
    }

    // A name without a value hands the container the reader's own value, which keeps a credential
    // off the page and out of the shell history.
    lines.extend(requirements.environment.iter().map(|name| format!("--env {name}")));

    lines.push(format!("--volume \"$PWD:{CONTAINER_WORKDIR}\""));

    lines.extend(
        requirements
            .host_caches()
            .map(|cache| format!("--volume \"{}:{}\"", cache.documented_path(), cache.container_path())),
    );

    lines.push(format!("--workdir {CONTAINER_WORKDIR}"));
    lines.push(image.as_str().to_owned());
    lines.extend(group_arguments(&run.args));

    render(&lines)
}

/// The program and arguments to execute for a run, with real values where the documented form
/// carries shell expansions.
///
/// A host folder is mounted only when one is given, which is how a run that needs the Smart Data
/// Models catalog, or keeps cursors, differs from one that does not. A native run inherits the
/// runner's environment, so only a container run is handed the `environment` variables, each by
/// name.
pub fn invocation(
    runtime: Runtime,
    directory: &Path,
    arguments: &[CommandLineToken],
    mounts: &[HostMount],
    environment: &[EnvironmentVariableName],
    network: ContainerNetwork,
    image: &ContainerImage,
) -> Invocation {
    let program = runtime.program();

    match runtime {
        Runtime::Native => Invocation {
            program,
            arguments: arguments.iter().map(|token| OsString::from(token.as_str())).collect(),
        },
        Runtime::Docker | Runtime::Podman => {
            let mut engine_arguments = vec![OsString::from("run"), OsString::from("--rm")];

            // Rootless Podman already maps the container's root to the invoking user, so forcing an
            // identity there writes files nobody on the host owns. Docker needs it, otherwise the
            // output directory comes back owned by root.
            if runtime == Runtime::Docker {
                engine_arguments.extend(user_arguments());
            }

            // A run that delivers to a broker reaches it at the same localhost URL its manifest
            // and its page name, which only holds when the container shares the host's network.
            match network {
                ContainerNetwork::Host => {
                    engine_arguments.push(OsString::from("--network"));
                    engine_arguments.push(OsString::from(network.to_string()));
                }
                ContainerNetwork::Isolated => (),
            }

            // The name alone, as the page documents it: the engine copies the runner's own value,
            // so a credential never appears among the arguments a process listing shows.
            engine_arguments.extend(environment.iter().flat_map(|name| [OsString::from("--env"), OsString::from(name.as_str())]));

            engine_arguments.push(OsString::from("--volume"));
            engine_arguments.push(mount(directory, CONTAINER_WORKDIR));

            engine_arguments.extend(
                mounts
                    .iter()
                    .flat_map(|host| [OsString::from("--volume"), mount(&host.path, host.cache.container_path())]),
            );

            engine_arguments.push(OsString::from("--workdir"));
            engine_arguments.push(OsString::from(CONTAINER_WORKDIR));
            engine_arguments.push(OsString::from(image.as_str()));
            engine_arguments.extend(arguments.iter().map(|token| OsString::from(token.as_str())));

            Invocation {
                program,
                arguments: engine_arguments,
            }
        }
    }
}

/// One `--volume` argument, built without going through text so that a host path that is not valid
/// UTF-8 still mounts.
fn mount(host: &Path, container: &str) -> OsString {
    let mut specification = OsString::from(host);
    specification.push(":");
    specification.push(container);

    specification
}

/// The lines of the host-binary form of a run.
fn native_lines(run: &Run) -> Vec<String> {
    let mut lines = vec![ProgramName::Cassiopeia.to_string()];
    lines.extend(group_arguments(&run.args));

    // The subcommand belongs on the first line, next to the program.
    match lines.len() {
        0 | 1 => lines,
        _more => {
            let subcommand = lines.remove(1);
            lines[0] = format!("{} {subcommand}", ProgramName::Cassiopeia);
            lines
        }
    }
}

/// The `--user` pair that keeps Docker from writing output owned by root.
#[cfg(unix)]
fn user_arguments() -> Vec<OsString> {
    vec![OsString::from("--user"), OsString::from(format!("{}:{}", getuid().as_raw(), getgid().as_raw()))]
}

/// Windows and other non-unix hosts have no uid to map, and Docker Desktop does not need one.
#[cfg(not(unix))]
fn user_arguments() -> Vec<OsString> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use crate::{
        cassiopeia_release::CassiopeiaRelease,
        command_line_token::CommandLineToken,
        container_image::ContainerImage,
        container_network::ContainerNetwork,
        environment_variable_name::EnvironmentVariableName,
        host_cache::{HostCache, HostMount},
        program_name::ProgramName,
        requirements::Requirements,
        run::Run,
        runtime::{Runtime, documented_container_command, documented_native_command, invocation},
    };
    use semver::Version;
    use std::{
        ffi::OsString,
        path::{Path, PathBuf},
    };

    fn image() -> ContainerImage {
        ContainerImage::release(&CassiopeiaRelease::from(Version::new(1, 0, 0)))
    }

    fn run() -> Run {
        Run {
            args: ["map", "--input", "data/element.json", "--output", "out"]
                .iter()
                .filter_map(|value| CommandLineToken::try_from((*value).to_owned()).ok())
                .collect(),
        }
    }

    fn api_key() -> Vec<EnvironmentVariableName> {
        EnvironmentVariableName::try_from("BRUSSELS_ODS_APIKEY".to_owned()).into_iter().collect()
    }

    #[test]
    fn the_native_command_puts_the_subcommand_beside_the_program() {
        assert_eq!(
            documented_native_command(&run()),
            "cassiopeia map \\\n    --input data/element.json \\\n    --output out"
        );
    }

    #[test]
    fn the_container_command_mounts_the_example_directory_as_the_working_directory() {
        let documented = documented_container_command(&run(), &Requirements::default(), ContainerNetwork::Isolated, &image());

        assert!(documented.contains("--volume \"$PWD:/data\""));
        assert!(documented.contains("--workdir /data"));
        assert!(documented.ends_with("--output out"));
    }

    #[test]
    fn a_run_without_the_catalog_mounts_no_schema_volume() {
        let documented = documented_container_command(&run(), &Requirements::default(), ContainerNetwork::Isolated, &image());

        assert!(!documented.contains("schemas"));
    }

    #[test]
    fn a_run_needing_the_catalog_mounts_the_schema_volume() {
        let requirements = Requirements {
            smart_data_models: true,
            ..Requirements::default()
        };
        let documented = documented_container_command(&run(), &requirements, ContainerNetwork::Isolated, &image());

        assert!(documented.contains("$HOME/.cache/cassiopeia-examples/schemas:/var/lib/cassiopeia/schemas"));
    }

    #[test]
    fn a_run_that_keeps_cursors_mounts_the_cursors_volume_after_the_catalog() {
        let requirements = Requirements {
            smart_data_models: true,
            cursors: true,
            ..Requirements::default()
        };
        let documented = documented_container_command(&run(), &requirements, ContainerNetwork::Isolated, &image());

        assert_eq!(
            documented
                .find("cassiopeia-examples/schemas:")
                .zip(documented.find("--volume \"$HOME/.cache/cassiopeia-examples/cursors:/var/lib/cassiopeia/cursors\""))
                .map(|(schemas, cursors)| schemas < cursors),
            Some(true)
        );
    }

    #[test]
    fn a_run_without_cursors_mounts_no_cursors_volume() {
        let documented = documented_container_command(&run(), &Requirements::default(), ContainerNetwork::Isolated, &image());

        assert!(!documented.contains("cursors"));
    }

    #[test]
    fn a_run_reading_an_environment_variable_documents_it_by_name_before_the_mounts() {
        let requirements = Requirements {
            environment: api_key(),
            ..Requirements::default()
        };
        let documented = documented_container_command(&run(), &requirements, ContainerNetwork::Isolated, &image());

        assert_eq!(
            documented
                .find("--env BRUSSELS_ODS_APIKEY")
                .zip(documented.find("--volume"))
                .map(|(env, volume)| env < volume),
            Some(true)
        );
    }

    #[test]
    fn a_run_reading_no_environment_variable_documents_no_env_flag() {
        let documented = documented_container_command(&run(), &Requirements::default(), ContainerNetwork::Isolated, &image());

        assert!(!documented.contains("--env"));
    }

    #[test]
    fn a_container_run_is_handed_each_environment_variable_by_name_alone() {
        let built = invocation(
            Runtime::Docker,
            Path::new("/tmp/example"),
            &run().args,
            &[],
            &api_key(),
            ContainerNetwork::Isolated,
            &image(),
        );

        assert!(built.arguments.windows(2).any(|pair| pair[0] == "--env" && pair[1] == "BRUSSELS_ODS_APIKEY"));
    }

    #[test]
    fn podman_is_invoked_without_a_user_mapping() {
        let built = invocation(
            Runtime::Podman,
            Path::new("/tmp/example"),
            &run().args,
            &[],
            &[],
            ContainerNetwork::Isolated,
            &image(),
        );

        assert_eq!(built.program, ProgramName::Podman);
        assert!(!built.arguments.iter().any(|argument| argument == "--user"));
    }

    #[test]
    fn a_container_run_with_a_cache_mounts_it_beside_the_example_directory() {
        let built = invocation(
            Runtime::Podman,
            Path::new("/tmp/example"),
            &run().args,
            &[HostMount {
                cache: HostCache::Schemas,
                path: PathBuf::from("/tmp/cache"),
            }],
            &[],
            ContainerNetwork::Isolated,
            &image(),
        );

        assert!(built.arguments.contains(&OsString::from("/tmp/example:/data")));
        assert!(built.arguments.contains(&OsString::from("/tmp/cache:/var/lib/cassiopeia/schemas")));
    }

    #[test]
    fn a_docker_run_that_keeps_cursors_mounts_a_host_folder_over_the_images_cursors_folder() {
        let built = invocation(
            Runtime::Docker,
            Path::new("/tmp/example"),
            &run().args,
            &[HostMount {
                cache: HostCache::Cursors,
                path: PathBuf::from("/tmp/cursors"),
            }],
            &[],
            ContainerNetwork::Isolated,
            &image(),
        );

        assert!(
            built
                .arguments
                .windows(2)
                .any(|pair| pair[0] == "--volume" && pair[1] == "/tmp/cursors:/var/lib/cassiopeia/cursors")
        );
    }

    #[test]
    fn a_broker_run_documents_and_invokes_host_networking() {
        let documented = documented_container_command(&run(), &Requirements::default(), ContainerNetwork::Host, &image());
        let built = invocation(
            Runtime::Docker,
            Path::new("/tmp/example"),
            &run().args,
            &[],
            &[],
            ContainerNetwork::Host,
            &image(),
        );

        assert!(documented.contains("--network host"));
        assert!(built.arguments.contains(&OsString::from("--network")));
        assert!(built.arguments.contains(&OsString::from("host")));
    }

    #[test]
    fn a_run_that_needs_no_broker_names_no_network() {
        let documented = documented_container_command(&run(), &Requirements::default(), ContainerNetwork::Isolated, &image());

        assert!(!documented.contains("--network"));
    }

    #[test]
    fn a_native_invocation_passes_the_arguments_through_unchanged() {
        let built = invocation(
            Runtime::Native,
            Path::new("/tmp/example"),
            &run().args,
            &[],
            &api_key(),
            ContainerNetwork::Isolated,
            &image(),
        );

        assert_eq!(built.program, ProgramName::Cassiopeia);
        assert_eq!(
            built.arguments,
            run().args.iter().map(|token| OsString::from(token.as_str())).collect::<Vec<OsString>>()
        );
    }
}
