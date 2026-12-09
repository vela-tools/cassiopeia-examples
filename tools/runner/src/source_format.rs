use serde::Deserialize;
use strum::{Display, EnumIter};

/// A source format an example ingests.
///
/// The variants name formats Cassiopeia reads, and the serialised form is the token the CLI's
/// `--type` flag and a manifest's `format` field use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Display, EnumIter)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum SourceFormat {
    /// Delimited text, with or without a header row.
    Csv,
    /// A JSON document, typically a top-level array of records.
    Json,
    /// `GeoJSON` features, each with a geometry.
    ///
    /// Kebab-case would write this `geo-json`, which Cassiopeia accepts only as a legacy alias. The
    /// token the `--type` flag and a manifest's `format` field take is `geojson`, so that is what a
    /// descriptor declares and what the index shows.
    #[serde(rename = "geojson")]
    #[strum(serialize = "geojson")]
    GeoJson,
    /// KML placemarks and folders.
    Kml,
    /// A zipped KML archive.
    Kmz,
    /// An XML document.
    Xml,
    /// A zipped ESRI shapefile.
    Shapefile,
    /// GRIB edition 1, which needs ecCodes on the host.
    Grib1,
    /// GRIB edition 2.
    Grib2,
    /// `NetCDF`, classic or `NetCDF-4`, holding a grid or CF station time series.
    ///
    /// Kebab-case would write this `net-cdf`. The token the `--type` flag and a manifest's `format`
    /// field take is `netcdf`, so that is what a descriptor declares and what the index shows.
    #[serde(rename = "netcdf")]
    #[strum(serialize = "netcdf")]
    NetCdf,
    /// An OGC `GeoPackage`, a SQLite file whose feature and attribute tables are collections.
    ///
    /// Kebab-case would write this `geo-package`, which Cassiopeia accepts only as an alias. The token
    /// the `--type` flag and a manifest's `format` field take is `geopackage`, so that is what a
    /// descriptor declares and what the index shows.
    #[serde(rename = "geopackage")]
    #[strum(serialize = "geopackage")]
    GeoPackage,
    /// An OGC `SensorThings` API server, read through its service root.
    ///
    /// Kebab-case would write this `sensor-things`. The token a manifest's `format` field takes is
    /// `sensorthings`, so that is what a descriptor declares and what the index shows.
    #[serde(rename = "sensorthings")]
    #[strum(serialize = "sensorthings")]
    SensorThings,
    /// An NGSI-v2 context broker, read through its API root.
    NgsiV2,
}

#[cfg(test)]
mod tests {
    use crate::source_format::SourceFormat;
    use serde::Deserialize;
    use strum::IntoEnumIterator;

    /// The shape a format list is read in, since a bare enum is not a TOML document.
    #[derive(Debug, Deserialize)]
    struct Declaration {
        formats: Vec<SourceFormat>,
    }

    #[test]
    fn geojson_is_read_and_printed_as_cassiopeia_writes_it() {
        let declaration: Result<Declaration, _> = toml::from_str("formats = [\"geojson\"]\n");

        assert_eq!(declaration.map(|declaration| declaration.formats).ok(), Some(vec![SourceFormat::GeoJson]));
        assert_eq!(SourceFormat::GeoJson.to_string(), "geojson");
    }

    #[test]
    fn netcdf_is_read_and_printed_as_one_word() {
        let declaration: Result<Declaration, _> = toml::from_str("formats = [\"netcdf\"]\n");

        assert_eq!(declaration.map(|declaration| declaration.formats).ok(), Some(vec![SourceFormat::NetCdf]));
        assert_eq!(SourceFormat::NetCdf.to_string(), "netcdf");
    }

    #[test]
    fn geopackage_is_read_and_printed_as_one_word() {
        let declaration: Result<Declaration, _> = toml::from_str("formats = [\"geopackage\"]\n");

        assert_eq!(declaration.map(|declaration| declaration.formats).ok(), Some(vec![SourceFormat::GeoPackage]));
        assert_eq!(SourceFormat::GeoPackage.to_string(), "geopackage");
    }

    #[test]
    fn sensorthings_is_read_and_printed_as_one_word() {
        let declaration: Result<Declaration, _> = toml::from_str("formats = [\"sensorthings\"]\n");

        assert_eq!(declaration.map(|declaration| declaration.formats).ok(), Some(vec![SourceFormat::SensorThings]));
        assert_eq!(SourceFormat::SensorThings.to_string(), "sensorthings");
    }

    #[test]
    fn ngsi_v2_is_read_and_printed_with_its_hyphen() {
        let declaration: Result<Declaration, _> = toml::from_str("formats = [\"ngsi-v2\"]\n");

        assert_eq!(declaration.map(|declaration| declaration.formats).ok(), Some(vec![SourceFormat::NgsiV2]));
        assert_eq!(SourceFormat::NgsiV2.to_string(), "ngsi-v2");
    }

    #[test]
    fn the_unhyphenated_ngsi_v2_token_is_rejected() {
        let declaration: Result<Declaration, _> = toml::from_str("formats = [\"ngsiv2\"]\n");

        assert!(declaration.is_err());
    }

    #[test]
    fn the_hyphenated_sensorthings_token_is_rejected() {
        let declaration: Result<Declaration, _> = toml::from_str("formats = [\"sensor-things\"]\n");

        assert!(declaration.is_err());
    }

    #[test]
    fn the_hyphenated_geopackage_token_is_rejected() {
        let declaration: Result<Declaration, _> = toml::from_str("formats = [\"geo-package\"]\n");

        assert!(declaration.is_err());
    }

    #[test]
    fn the_legacy_hyphenated_geojson_token_is_rejected() {
        let declaration: Result<Declaration, _> = toml::from_str("formats = [\"geo-json\"]\n");

        assert!(declaration.is_err());
    }

    #[test]
    fn every_format_reads_back_the_token_it_prints() {
        for format in SourceFormat::iter() {
            let text = format!("formats = [\"{format}\"]\n");
            let declaration: Result<Declaration, _> = toml::from_str(&text);

            assert_eq!(declaration.map(|declaration| declaration.formats).ok(), Some(vec![format]));
        }
    }

    #[test]
    fn a_format_cassiopeia_does_not_read_is_rejected() {
        let declaration: Result<Declaration, _> = toml::from_str("formats = [\"parquet\"]\n");

        assert!(declaration.is_err());
    }
}
