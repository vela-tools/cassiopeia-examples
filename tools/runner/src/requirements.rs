use crate::{environment_variable_name::EnvironmentVariableName, host_cache::HostCache};
use serde::Deserialize;

/// What an example needs from its environment beyond Cassiopeia itself.
///
/// A broker is not here: it is not a yes-or-no question, because the runner also has to know which
/// compose file starts it and where it answers, so it has a `[context-broker]` block of its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct Requirements {
    /// The run validates against a published Smart Data Model, so it needs the schema catalog.
    pub smart_data_models: bool,

    /// The environment variables the run reads, such as an API key its manifest sends as a request
    /// header. A native run inherits them; a container run is handed each one by name, so its value
    /// never appears on a command line or on the page.
    pub environment: Vec<EnvironmentVariableName>,

    /// The run keeps cursors, the positions an incremental read resumes from. A native run keeps them
    /// in Cassiopeia's own cursors folder; a container run mounts a host folder over the image's,
    /// which belongs to `root`, so the user Docker runs the container as could not write it.
    pub cursors: bool,
}

impl Requirements {
    /// The host folders a container run mounts, in the order a page lists them.
    pub fn host_caches(&self) -> impl Iterator<Item = HostCache> {
        [(self.smart_data_models, HostCache::Schemas), (self.cursors, HostCache::Cursors)]
            .into_iter()
            .filter_map(|(needed, cache)| needed.then_some(cache))
    }
}

#[cfg(test)]
mod tests {
    use crate::{host_cache::HostCache, requirements::Requirements};

    #[test]
    fn an_absent_block_needs_nothing() {
        let requirements = Requirements::default();

        assert!(!requirements.smart_data_models);
        assert_eq!(requirements.environment.len(), 0);
        assert!(!requirements.cursors);
        assert_eq!(requirements.host_caches().count(), 0);
    }

    #[test]
    fn a_run_that_keeps_cursors_says_so() {
        let requirements: Result<Requirements, _> = toml::from_str("cursors = true\n");

        assert_eq!(requirements.map(|requirements| requirements.cursors).ok(), Some(true));
    }

    #[test]
    fn the_catalog_folder_comes_before_the_cursors_folder() {
        let requirements = Requirements {
            smart_data_models: true,
            cursors: true,
            ..Requirements::default()
        };

        assert_eq!(
            requirements.host_caches().collect::<Vec<HostCache>>(),
            vec![HostCache::Schemas, HostCache::Cursors]
        );
    }

    #[test]
    fn a_run_that_keeps_only_cursors_mounts_only_the_cursors_folder() {
        let requirements = Requirements {
            cursors: true,
            ..Requirements::default()
        };

        assert_eq!(requirements.host_caches().collect::<Vec<HostCache>>(), vec![HostCache::Cursors]);
    }

    #[test]
    fn a_block_is_read_with_kebab_case_keys() {
        let requirements: Result<Requirements, _> = toml::from_str("smart-data-models = true\n");

        assert_eq!(requirements.map(|requirements| requirements.smart_data_models).ok(), Some(true));
    }

    #[test]
    fn an_empty_block_defaults_its_keys() {
        let requirements: Result<Requirements, _> = toml::from_str("");

        assert_eq!(requirements.ok(), Some(Requirements::default()));
    }

    #[test]
    fn the_environment_variables_a_run_reads_are_listed_by_name() {
        let requirements: Result<Requirements, _> = toml::from_str("environment = [\"BRUSSELS_ODS_APIKEY\"]\n");

        assert_eq!(
            requirements
                .map(|requirements| requirements.environment.iter().map(|name| name.as_str().to_owned()).collect::<Vec<String>>())
                .ok(),
            Some(vec!["BRUSSELS_ODS_APIKEY".to_owned()])
        );
    }

    #[test]
    fn an_environment_variable_name_a_manifest_could_not_read_is_rejected() {
        let requirements: Result<Requirements, _> = toml::from_str("environment = [\"API-KEY\"]\n");

        assert!(requirements.is_err());
    }

    #[test]
    fn an_unknown_requirement_is_rejected() {
        let requirements: Result<Requirements, _> = toml::from_str("gdal = true\n");

        assert!(requirements.is_err());
    }

    #[test]
    fn a_broker_is_not_a_requirement_flag() {
        let requirements: Result<Requirements, _> = toml::from_str("context-broker = true\n");

        assert!(requirements.is_err());
    }
}
