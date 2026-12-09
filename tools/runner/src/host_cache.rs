use std::{env, ffi::OsString, fs, io, path::PathBuf};
use strum::Display;
use thiserror::Error;

/// What a container run keeps on the host between runs, each kind in a folder of its own.
///
/// A container started with `--rm` would discard both with it, and Docker runs it as the invoking
/// user, who cannot write the image's own folders for them: those belong to `root`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Display)]
#[strum(serialize_all = "kebab-case")]
pub enum HostCache {
    /// The Smart Data Models catalog, downloaded once and read by every example that validates.
    Schemas,

    /// The cursor stores of incremental reads, so that a later run resumes where an earlier one
    /// stopped, as a native run does from Cassiopeia's own cursors folder.
    Cursors,
}

impl HostCache {
    /// Where Cassiopeia's image reads and writes this folder.
    pub const fn container_path(self) -> &'static str {
        match self {
            HostCache::Schemas => "/var/lib/cassiopeia/schemas",
            HostCache::Cursors => "/var/lib/cassiopeia/cursors",
        }
    }

    /// Where a page tells the reader to keep this folder, matching what [`HostCache::location`]
    /// resolves for a reader whose `XDG_CACHE_HOME` is unset.
    pub const fn documented_path(self) -> &'static str {
        match self {
            HostCache::Schemas => "$HOME/.cache/cassiopeia-examples/schemas",
            HostCache::Cursors => "$HOME/.cache/cassiopeia-examples/cursors",
        }
    }

    /// Where this folder is kept.
    ///
    /// The path follows the XDG base directory specification: `XDG_CACHE_HOME` when it is set, and
    /// `$HOME/.cache` otherwise.
    pub fn location(self) -> Result<PathBuf, HostCacheError> {
        resolve(self, env::var_os("XDG_CACHE_HOME"), env::var_os("HOME"))
    }

    /// The folder, created if it is not there yet.
    ///
    /// A container mounts this path, and an engine asked to mount a path that does not exist creates
    /// it as a root-owned directory the run cannot then write to.
    pub fn prepare(self) -> Result<HostMount, HostCacheError> {
        let path = self.location()?;

        match fs::create_dir_all(&path) {
            Ok(()) => Ok(HostMount { cache: self, path }),
            Err(source) => Err(HostCacheError::Uncreatable { cache: self, path, source }),
        }
    }
}

/// A host folder a container run mounts over the image's folder for the same kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostMount {
    /// What the folder holds, which decides where the container sees it.
    pub cache: HostCache,

    /// The folder on the host.
    pub path: PathBuf,
}

/// The folder of one kind for one environment.
///
/// Separate from [`HostCache::location`] so the two variables can be tested without setting
/// process-wide state.
fn resolve(cache: HostCache, cache_home: Option<OsString>, home: Option<OsString>) -> Result<PathBuf, HostCacheError> {
    let base = match cache_home {
        Some(configured) => PathBuf::from(configured),
        None => PathBuf::from(home.ok_or(HostCacheError::Homeless { cache })?).join(".cache"),
    };

    Ok(base.join("cassiopeia-examples").join(cache.to_string()))
}

/// Why a host folder could not be placed.
#[derive(Debug, Error)]
pub enum HostCacheError {
    /// Neither variable that could say where the folder belongs is set.
    #[error("neither XDG_CACHE_HOME nor HOME is set, so the {cache} folder has nowhere to live")]
    Homeless {
        /// The kind of folder that was being placed.
        cache: HostCache,
    },

    /// The directory could not be created.
    #[error("cannot create the {cache} folder at {path}: {source}")]
    Uncreatable {
        /// The kind of folder that was being placed.
        cache: HostCache,
        /// The folder.
        path: PathBuf,
        /// The underlying filesystem failure.
        source: io::Error,
    },
}

#[cfg(test)]
mod tests {
    use crate::host_cache::{HostCache, HostCacheError, resolve};
    use std::{ffi::OsString, path::PathBuf};

    #[test]
    fn the_configured_cache_directory_is_used_when_it_is_set() {
        let path = resolve(HostCache::Schemas, Some(OsString::from("/var/cache")), Some(OsString::from("/home/reader")));

        assert_eq!(path.ok(), Some(PathBuf::from("/var/cache/cassiopeia-examples/schemas")));
    }

    #[test]
    fn the_home_directory_carries_the_cache_when_nothing_is_configured() {
        let path = resolve(HostCache::Schemas, None, Some(OsString::from("/home/reader")));

        assert_eq!(path.ok(), Some(PathBuf::from("/home/reader/.cache/cassiopeia-examples/schemas")));
    }

    #[test]
    fn cursors_are_kept_in_a_folder_of_their_own_beside_the_catalog() {
        let path = resolve(HostCache::Cursors, None, Some(OsString::from("/home/reader")));

        assert_eq!(path.ok(), Some(PathBuf::from("/home/reader/.cache/cassiopeia-examples/cursors")));
    }

    #[test]
    fn the_documented_path_names_the_folder_the_home_directory_carries() {
        for cache in [HostCache::Schemas, HostCache::Cursors] {
            let resolved = resolve(cache, None, Some(OsString::from("$HOME")));

            assert_eq!(resolved.ok(), Some(PathBuf::from(cache.documented_path())));
        }
    }

    #[test]
    fn an_environment_with_neither_variable_is_reported_rather_than_guessed() {
        assert!(matches!(
            resolve(HostCache::Cursors, None, None),
            Err(HostCacheError::Homeless { cache: HostCache::Cursors })
        ));
    }
}
