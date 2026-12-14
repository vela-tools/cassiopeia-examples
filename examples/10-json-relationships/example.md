# Building JSON relationships across a hierarchy

The four source files describe regions, subregions, countries, and states. The mappings create one entity type for each level and connect them with NGSI-LD relationships. Country entities also reuse the multilingual `name` from the [previous example](../08-json-language-property/example.md), along with a nested object, a structured array, and a location.

## Get the data

All four files come from [dr5hn/countries-states-cities-database](https://github.com/dr5hn/countries-states-cities-database), under the Open Database License (ODbL). There are 6 regions, 22 subregions, 250 countries, and 5327 states.

Download them into this example's `data` directory:

```bash
curl --fail --location --output data/regions.json https://raw.githubusercontent.com/dr5hn/countries-states-cities-database/master/json/regions.json
curl --fail --location --output data/subregions.json https://raw.githubusercontent.com/dr5hn/countries-states-cities-database/master/json/subregions.json
curl --fail --location --output data/countries.json https://raw.githubusercontent.com/dr5hn/countries-states-cities-database/master/json/countries.json
curl --fail --location --output data/states.json https://raw.githubusercontent.com/dr5hn/countries-states-cities-database/master/json/states.json
```

## The links between the files

Each record carries its parent's ID. A subregion has a `region_id`, a country has `region_id` and `subregion_id`, and a state has `country_id`. The mappings use those foreign keys to build the relationships:

```text
Region  ←  Subregion  ←  Country  ←  State
              ↑___________/
```

## How a relationship is keyed

An NGSI-LD relationship points to another entity by URN. A `Relationship` therefore needs the target identifier and, optionally, the target type. The `object` is a [URI template](https://vela-tools.github.io/cassiopeia/docs/guides/templates#uri-templates) that builds the identifier from the foreign key, and `objectType` names the type of the entity it points to:

```json5
region: {
    type: "Relationship",
    object: "urn:ngsi-ld:Region:{{ region_id }}",
    objectType: "Region",
},
```

The template renders `urn:ngsi-ld:Region:<region_id>`. The region mapping gives its entity the same identifier, `id: "urn:ngsi-ld:Region:{{ id }}"`, so the relationship resolves without looking up the target. Both templates insert a plain integer, which a URI template writes as its digits.

The object URN is computed from the record, so source order does not matter. A country can point to a subregion that has not been produced yet. If a foreign key is missing, the `object` resolves to nothing and Cassiopeia omits the relationship. Antarctica has no subregion ID, so its `Country` entity has a `region` link but no `subregion` link.

## Richer attribute shapes

A few richer attribute shapes appear in the country mapping. A **nested object** Property gathers three flat source fields into one structured value. An object in a `value` position builds a JSON object member by member:

```json5
currency: {
    value: {
        code: "{{ currency }}",
        name: "{{ currency_name }}",
        symbol: "{{ currency_symbol }}",
    },
},
```

A **structured array** Property carries a value that is already a list of objects, such as the country's timezones. A plain reference to a field that holds a list writes the list as one value, with no reading needed:

```json5
timezones: { value: "{{ timezones }}" },
```

The country mapping also writes `population`, `gdp`, and `area_sq_km` as the numbers the source holds, builds `location` as a GeoJSON point from the coordinate pair, whose decimal-degree strings are read as numbers, and copies the ISO codes, calling code, capital, and top-level domain as the text the source holds. The numeric code, such as `"004"`, keeps its meaningful leading zeros because the source stores it as text, and a value that is already text is written as it is.

## Write the mappings

Each source has a mapping, and each mapping carries the same multilingual `name` block. [subregion.json5](subregion.json5) is the smallest mapping that shows a relationship:

```json5
{
    version: "v5",
    entities: {
        subregion: {
            id: "urn:ngsi-ld:Subregion:{{ id }}",
            type: "Subregion",
            name: {
                type: "LanguageProperty",
                languageMap: {
                    en: "{{ name }}",
                    de: "{{ translations.de }}",
                    fr: "{{ translations.fr }}",
                    es: "{{ translations.es }}",
                    ru: "{{ translations.ru }}",
                    "pt-BR": "{{ translations | get(key='pt-BR') }}",
                    "zh-CN": "{{ translations | get(key='zh-CN') }}",
                },
            },
            // A subregion belongs to one region. The foreign key `region_id` fills in
            // `urn:ngsi-ld:Region:<region_id>`, which is exactly the id the region mapping gives
            // that entity.
            region: {
                type: "Relationship",
                object: "urn:ngsi-ld:Region:{{ region_id }}",
                objectType: "Region",
            },
            wikidataId: { value: "{{ wikiDataId }}" },
        },
    },
}
```

[country.json5](country.json5) adds the two relationships and richer shapes, while [region.json5](region.json5) and [state.json5](state.json5) complete the set. Each mapping holds one entity template, labelled after its type, and a relationship in one mapping names an identifier that a template in another mints. The `get` filter reads the hyphenated `pt-BR` and `zh-CN` tags and returns nothing for a missing translation, so the smaller subregion records still map cleanly.

## Write the manifest

One manifest binds all four sources to their mappings and shares the output:

```json5
{
    version: "v1",
    inputs: [
        {
            source: "data/regions.json",
            mapping: "region.json5",
            format: "json",
        },
        {
            source: "data/subregions.json",
            mapping: "subregion.json5",
            format: "json",
        },
        {
            source: "data/countries.json",
            mapping: "country.json5",
            format: "json",
        },
        {
            source: "data/states.json",
            mapping: "state.json5",
            format: "json",
        },
    ],
    output: {
        target: "file",
        directory: "out",
        context: "none",
    },
}
```

## Run it

```bash
cassiopeia map \
    --manifest manifest.json5
```

The same run in a container mounts this directory at `/data` and makes it the working directory, so the paths do not change. For Podman, replace `docker` with `podman` and drop the `--user` line: rootless Podman already maps the container's root to your user.

```bash
docker run --rm \
    --user "$(id -u):$(id -g)" \
    --volume "$PWD:/data" \
    --workdir /data \
    ghcr.io/vela-tools/cassiopeia:v1.3.1 \
    map \
    --manifest manifest.json5
```

From the repository root, the runner downloads the dataset, runs the mapping, and checks the output in one step:

```bash
cargo run -- run 10
cargo run -- run 10 --runtime docker
```

The run reads all four sources and writes one file per entity type: `out/Region.json` (6), `out/Subregion.json` (22), `out/Country.json` (250), and `out/State.json` (5,327). None of the four types has a published schema, so every entity is written without a schema check and the run counts that once per entity as `schema-absent`.

## Read the result

Slovenia's `Country` entity contains its multilingual name, both hierarchy relationships, the nested currency object, and the timezones array:

```json
{
    "id": "urn:ngsi-ld:Country:201",
    "type": "Country",
    "name": {
        "type": "LanguageProperty",
        "languageMap": {
            "en": "Slovenia",
            "de": "Slowenien",
            "fr": "Slovénie",
            "es": "Eslovenia",
            "ru": "Словения",
            "pt-BR": "Eslovênia",
            "zh-CN": "斯洛文尼亚"
        }
    },
    "nativeName": {
        "type": "Property",
        "value": "Slovenija"
    },
    "region": {
        "type": "Relationship",
        "object": "urn:ngsi-ld:Region:4",
        "objectType": "Region"
    },
    "subregion": {
        "type": "Relationship",
        "object": "urn:ngsi-ld:Subregion:16",
        "objectType": "Subregion"
    },
    "alpha2Code": {
        "type": "Property",
        "value": "SI"
    },
    "numericCode": {
        "type": "Property",
        "value": "705"
    },
    "capitalCity": {
        "type": "Property",
        "value": "Ljubljana"
    },
    "currency": {
        "type": "Property",
        "value": {
            "code": "EUR",
            "name": "Euro",
            "symbol": "€"
        }
    },
    "population": {
        "type": "Property",
        "value": 2130638
    },
    "timezones": {
        "type": "Property",
        "value": [
            {
                "zoneName": "Europe/Ljubljana",
                "gmtOffset": 3600,
                "gmtOffsetName": "UTC+01:00",
                "abbreviation": "CET",
                "tzName": "Central European Time"
            }
        ]
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                14.81666666,
                46.11666666
            ]
        }
    }
}
```

California's `State` entity links up to its country:

```json
{
    "id": "urn:ngsi-ld:State:1416",
    "type": "State",
    "name": {
        "type": "LanguageProperty",
        "languageMap": {
            "en": "California",
            "de": "Kalifornien",
            "fr": "Californie",
            "es": "California",
            "ru": "Калифорния",
            "pt-BR": "Califórnia",
            "zh-CN": "加利福尼亚州"
        }
    },
    "country": {
        "type": "Relationship",
        "object": "urn:ngsi-ld:Country:233",
        "objectType": "Country"
    },
    "code": {
        "type": "Property",
        "value": "US-CA"
    },
    "stateType": {
        "type": "Property",
        "value": "state"
    },
    "timezone": {
        "type": "Property",
        "value": "America/Los_Angeles"
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                -118.755997,
                36.7014631
            ]
        }
    }
}
```

All 5,605 records became entities. Missing values affect only their own attributes: the four states without coordinates have no `location`, and Antarctica, Bouvet Island, and Heard Island and McDonald Islands have no `subregion`. The rest of each entity is still written.
