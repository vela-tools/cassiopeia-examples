# Reading the weather stations of two NGSI-v2 brokers

An NGSI-v2 context broker, such as FIWARE's [Orion Context Broker](https://fiware-orion.readthedocs.io/), keeps the current state of a city's sensors as entities and serves them through the NGSI-v2 API, the API that came before NGSI-LD. Cassiopeia reads such a broker from its API root, the URL every request of the API is addressed under, and writes what it reads as NGSI-LD entities. This example reads the current state of two brokers in one run, the weather stations of Porto and of Heidelberg, through one mapping, and writes one `WeatherObserved` entity per station. The stations report every few minutes, so what the run writes changes with them. [Example 53](../53-ngsi-v2-broker-mirror/example.md) reads only what changed, into an NGSI-LD broker, and [example 54](../54-ngsi-v2-scaffolded-mappings/example.md) lets Cassiopeia write the mappings.

## Get the data

There is no file to download. Porto's broker is run by Associação Porto Digital for the City of Porto, at the API root `https://broker.fiware.urbanplatform.portodigital.pt/v2`, and answers without a key. The city's open data portal publishes its weather stations as the dataset [Registos de meteorologia (rede sensores da Porto Digital)](https://dadosabertos.cm-porto.pt/dataset/urban-platform-weather-observed) under CC0 1.0.

Heidelberg's data platform serves each of its datasets under an API root of its own. The weather stations of the city's Amt für Umweltschutz, Gewerbeaufsicht und Energie are at `https://api.datenplattform.heidelberg.de/ckan/or/environment/main/barani/v2`, published on GovData as [Wetterstationen der Stadt Heidelberg (Barani)](https://www.govdata.de/suche/daten/wetterstationen-der-stadt-heidelberg-barani). Its resource "Echtzeitdaten-API (ORION-V2) als JSON" is under CC0 1.0. The platform's gateway wants the dataset's key, which the city prints for everyone: it is the `api-key` parameter in that resource's URL. Copy it from there and put it in the environment of the shell that runs the example:

```bash
export HEIDELBERG_BARANI_API_KEY='the-api-key-from-the-resource-url'
```

Before writing a mapping, list the entity types each broker holds:

```bash
cassiopeia ngsi-v2 types https://broker.fiware.urbanplatform.portodigital.pt/v2
```

Porto's broker listed 18 types when this was written. These are the rows of `WeatherObserved`:

```text
type                                 entities  attribute                  attribute types
WeatherObserved                      13        atmosphericPressure        Number
WeatherObserved                      13        dateExpires                DateTime
WeatherObserved                      13        dateObserved               DateTime, StructuredValue, Text
WeatherObserved                      13        dewPoint                   Number, StructuredValue
WeatherObserved                      13        gustSpeed                  Number
WeatherObserved                      13        location                   StructuredValue, geo:json
WeatherObserved                      13        name                       StructuredValue, Text
WeatherObserved                      13        owner                      Array, StructuredValue, Text
WeatherObserved                      13        precipitation              Number, StructuredValue
WeatherObserved                      13        relativeHumidity           None, Number, StructuredValue
WeatherObserved                      13        solarRadiation             Number
WeatherObserved                      13        source                     Text, URL
WeatherObserved                      13        temperature                None, Number, StructuredValue
WeatherObserved                      13        uVIndexMax                 Number
WeatherObserved                      13        uv_index                   Number
WeatherObserved                      13        weatherType                Text
WeatherObserved                      13        windDirection              Number, StructuredValue
WeatherObserved                      13        windSpeed                  None, Number, StructuredValue
```

Each row is one attribute name the broker reports for the type, with every attribute type it reports under that name. The listing is the broker's own summary, not a read of the entities: every one of the 13 stations read for this page served `location` as `geo:json` and `temperature` as a `Number`. Heidelberg's gateway wants the key on this request too, sent as a header:

```bash
cassiopeia ngsi-v2 types https://api.datenplattform.heidelberg.de/ckan/or/environment/main/barani/v2 \
    --input-header "X-Gravitee-Api-Key: $HEIDELBERG_BARANI_API_KEY"
```

It listed two types, `RainCorrection` with 10 attributes and `WeatherObserved` with 53. These are the rows the mapping reads:

```text
type             entities  attribute                  attribute types
WeatherObserved  44        atmosphericPressure        Number
WeatherObserved  44        dateObserved               DateTime, Text
WeatherObserved  44        location                   geo:json
WeatherObserved  44        name                       Text
WeatherObserved  44        temperature                Number
```

Not all 44 are stations. The broker also serves each station's rain correction under the type `WeatherObserved`, with an id such as `urn:ngsiv2:RainCorrection:DE_Heidelberg_69117_35`, and those 19 entities have no location. [The manifest](#the-manifest) leaves them out.

One station of each broker, with the attributes the mapping reads:

```bash
curl 'https://broker.fiware.urbanplatform.portodigital.pt/v2/entities/urn:ngsi-ld:WeatherObserved:porto:weather:ubiwhere:5b87a6eb0dde591949bb8b5e?attrs=name,dateObserved,temperature,atmosphericPressure,location'
curl -H "X-Gravitee-Api-Key: $HEIDELBERG_BARANI_API_KEY" \
    'https://api.datenplattform.heidelberg.de/ckan/or/environment/main/barani/v2/entities/urn:ngsiv2:WeatherObserved:DE_Heidelberg_69120_34?attrs=name,dateObserved,temperature,atmosphericPressure,location,servicePath'
```

Without `attrs`, a broker serves every attribute of the entity. A Heidelberg station has about fifty, half of them without a value.

## Get the schema

`WeatherObserved` is a published Smart Data Model. Download the catalog once, so both validation and the model's `@context` can be resolved:

```bash
cassiopeia sdm download
```

## The record shape

A read asks the broker for the entities of the types its mappings name, page by page, writes them to a snapshot, and gives the mapping one record per entity. This is the Heidelberg station above as the broker served it to the read on 9 December 2026, cut to the attributes the mapping reads. The read asks for the builtin attributes and metadata too, the creation and modification times of the entity and of each attribute, and the entity's service path:

```json
{
    "id": "urn:ngsiv2:WeatherObserved:DE_Heidelberg_69120_34",
    "type": "WeatherObserved",
    "servicePath": { "type": "Text", "value": "/main/barani", "metadata": {} },
    "dateCreated": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z", "metadata": {} },
    "dateModified": { "type": "DateTime", "value": "2023-05-08T08:17:00.002Z", "metadata": {} },
    "name": {
        "type": "Text",
        "value": "MeteoHelix_09_Neuenheim_Bürgeramt",
        "metadata": {
            "description": { "type": "Text", "value": "The name of the item." },
            "dateCreated": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z" },
            "dateModified": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z" }
        }
    },
    "dateObserved": {
        "type": "DateTime",
        "value": "2023-05-08T08:16:59.195Z",
        "metadata": {
            "timestamp": { "type": "DateTime", "value": "2023-05-08T08:16:59.195Z" },
            "dateCreated": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z" },
            "dateModified": { "type": "DateTime", "value": "2023-05-08T08:17:00.001Z" }
        }
    },
    "temperature": {
        "type": "Number",
        "value": 104.7,
        "metadata": {
            "average": { "type": "Number", "value": 104.7 },
            "description": { "type": "Text", "value": "Temperature of the item." },
            "unitCode": { "type": "Text", "value": "CEL" },
            "unitSymbol": { "type": "Text", "value": "°C" },
            "dateCreated": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z" },
            "dateModified": { "type": "DateTime", "value": "2023-05-08T07:37:03.152Z" }
        }
    },
    "atmosphericPressure": {
        "type": "Number",
        "value": 1319.15,
        "metadata": {
            "description": { "type": "Text", "value": "The atmospheric pressure observed." },
            "unitCode": { "type": "Text", "value": "A97" },
            "unitSymbol": { "type": "Text", "value": "hPa" },
            "dateCreated": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z" },
            "dateModified": { "type": "DateTime", "value": "2023-05-08T07:37:03.152Z" }
        }
    },
    "location": {
        "type": "geo:json",
        "value": { "type": "Point", "coordinates": [8.690552234, 49.414989802] },
        "metadata": {
            "dateCreated": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z" },
            "dateModified": { "type": "DateTime", "value": "2023-05-08T08:17:00.002Z" }
        }
    }
}
```

Cassiopeia builds this record from it:

```json
{
    "broker": {
        "url": "https://api.datenplattform.heidelberg.de/ckan/or/environment/main/barani/v2",
        "host": "api.datenplattform.heidelberg.de"
    },
    "entity": {
        "id": "urn:ngsiv2:WeatherObserved:DE_Heidelberg_69120_34",
        "type": "WeatherObserved",
        "servicePath": "/main/barani",
        "dateCreated": "2022-11-04T10:08:51.004Z",
        "dateModified": "2023-05-08T08:17:00.002Z"
    },
    "attributes": {
        "name": {
            "type": "Text",
            "value": "MeteoHelix_09_Neuenheim_Bürgeramt",
            "metadata": {
                "description": { "type": "Text", "value": "The name of the item." },
                "dateCreated": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z" },
                "dateModified": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z" }
            }
        },
        "dateObserved": {
            "type": "DateTime",
            "value": "2023-05-08T08:16:59.195Z",
            "metadata": {
                "timestamp": { "type": "DateTime", "value": "2023-05-08T08:16:59.195Z" },
                "dateCreated": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z" },
                "dateModified": { "type": "DateTime", "value": "2023-05-08T08:17:00.001Z" }
            }
        },
        "temperature": {
            "type": "Number",
            "value": 104.7,
            "metadata": {
                "average": { "type": "Number", "value": 104.7 },
                "description": { "type": "Text", "value": "Temperature of the item." },
                "unitCode": { "type": "Text", "value": "CEL" },
                "unitSymbol": { "type": "Text", "value": "°C" },
                "dateCreated": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z" },
                "dateModified": { "type": "DateTime", "value": "2023-05-08T07:37:03.152Z" }
            }
        },
        "atmosphericPressure": {
            "type": "Number",
            "value": 1319.15,
            "metadata": {
                "description": { "type": "Text", "value": "The atmospheric pressure observed." },
                "unitCode": { "type": "Text", "value": "A97" },
                "unitSymbol": { "type": "Text", "value": "hPa" },
                "dateCreated": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z" },
                "dateModified": { "type": "DateTime", "value": "2023-05-08T07:37:03.152Z" }
            }
        },
        "location": {
            "type": "geo:json",
            "value": { "type": "Point", "coordinates": [8.690552234, 49.414989802] },
            "metadata": {
                "dateCreated": { "type": "DateTime", "value": "2022-11-04T10:08:51.004Z" },
                "dateModified": { "type": "DateTime", "value": "2023-05-08T08:17:00.002Z" }
            },
            "geometry": { "type": "Point", "coordinates": [8.690552234, 49.414989802] }
        }
    }
}
```

The record has the same shape for every broker. `broker` names the API root the entity was read from. `entity` holds the entity's own members, the builtins among them, so no attribute can shadow them. `attributes` holds every other attribute by the name the broker serves it under, with its type, its value and its metadata as served. A location gains `geometry`, its value as a GeoJSON geometry, whichever of the NGSI-v2 location types it was served as. Porto's stations give the same shape without `servicePath`, which a broker older than Orion 3.11.0 does not serve, and without any metadata but the builtins. [NGSI-v2 records](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#ngsi-v2-records) gives every member.

The mapping reads `entity.id`, `entity.servicePath` and `entity.dateExpires`, the values of `name`, `dateObserved`, `temperature` and `atmosphericPressure`, the `unitCode` metadata of the last two, and the geometry of `location`. It ignores everything else.

## The manifest

```json5
{
    version: "v1",
    inputs: [
        {
            source: "https://broker.fiware.urbanplatform.portodigital.pt/v2",
            format: "ngsi-v2",
            mappings: [
                {
                    collection: "WeatherObserved",
                    mapping: "weather-observed.json5",
                },
            ],
        },
        {
            source: "https://api.datenplattform.heidelberg.de/ckan/or/environment/main/barani/v2",
            format: "ngsi-v2",
            headers: { "X-Gravitee-Api-Key": "${HEIDELBERG_BARANI_API_KEY}" },
            mappings: [
                {
                    collection: "WeatherObserved",
                    mapping: "weather-observed.json5",
                },
            ],
            ngsiV2: {
                idPattern: "^urn:ngsiv2:WeatherObserved:",
            },
        },
    ],
    output: {
        target: "file",
        directory: "out",
        context: "default",
        validation: {
            mode: "fail-when-schema",
        },
    },
}
```

- `source` is the broker's API root, and `format: "ngsi-v2"` is required: a URL is never detected as a broker.
- `mappings` routes each entity to the mapping of its type, and the read asks the broker for the types it names, so every request sends `type=WeatherObserved` and nothing else is fetched. Both inputs name the same mapping.
- `headers` is sent with every request to Heidelberg's gateway. `${HEIDELBERG_BARANI_API_KEY}` is read from the environment when the manifest loads, so the key is never written into the file, and a run without it stops before anything is fetched. A key never goes in the API root, so no URL a read requests, logs or writes carries one.
- `idPattern` is a regular expression the broker applies to every id, and it keeps the stations: the rain corrections the listing counted among the 44 have no location, which `WeatherObserved` requires, and under `fail-when-schema` one invalid entity would stop the run.
- Neither input names a tenant or service paths, so each reads its broker's default tenant and every service path. A broker that keeps its entities in a tenant is read with `ngsiV2: { tenant: "smartcity" }`, sent as `Fiware-Service`, and the read narrows to some service paths with `servicePaths`, sent as `Fiware-ServicePath`. [Reading a broker](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#reading-a-broker) gives every setting.

The two reads differ because the brokers do. Heidelberg's broker is an Orion 3.12.0, and Porto's an Orion 2.3.0, of November 2019, as each broker's `/version` says. Every request of a read sends `options=skipForwarding`, which keeps it to the broker's own entities and away from the context providers registered with it, and Orion knows the option only since 3.1.0. Porto's broker refuses it:

```bash
curl 'https://broker.fiware.urbanplatform.portodigital.pt/v2/entities?type=WeatherObserved&limit=1&options=skipForwarding'
```

```text
{"error":"BadRequest","description":"Invalid value for URI param /options/"}
```

The read then asks the broker whether it holds a registration, with `GET /v2/registrations?limit=1`, and Porto's answers `[]`. A broker without registrations forwards nothing, so the read starts again without the option, and gets exactly what the option would have given. It asks once more after its last page, so a registration made during the read stops it before anything is written. That is three requests more than Heidelberg's broker costs, and nothing to set: [Brokers older than Orion 3.1.0](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#brokers-older-than-orion-310) gives the whole of it.

Porto's broker is also older than Orion 3.11.0, so it serves no `servicePath`. A read of every service path cannot tell two entities apart that share an id and a type in two paths, and the run says so once:

```text
! `https://broker.fiware.urbanplatform.portodigital.pt/v2` served 13 entities without the service path they are stored under, though the read spans several paths, so each is identified by its id and type alone; a broker older than Orion 3.11.0 serves no `servicePath`
```

Porto's ids are unique on their own, so the warning costs nothing here. [Identity](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#identity) covers the case where it would.

## The mapping

```json5
id: "{% if entity.id is starting_with(pat='urn:ngsi-ld:') %}{{ entity.id | safe }}{% else %}urn:ngsi-ld:WeatherObserved:{{ entity.id }}{% endif %}",
dataModel: "dataModel.Weather/WeatherObserved",
```

An NGSI-LD id is a URI (ETSI GS CIM 009 v1.9.1, clause 4.5.1). Porto's ids are in the `urn:ngsi-ld:` namespace already, so the template keeps them, and `safe` keeps them from being encoded a second time. Heidelberg's ids are in a namespace of the city's own, so the template wraps them as `urn:ngsi-ld:WeatherObserved:<id>`, the id encoded as any value inserted into a [URI template](https://vela-tools.github.io/cassiopeia/docs/guides/templates#uri-templates) is. The test runs on every id, since either broker could serve an id of the other kind tomorrow. `dataModel` binds the Smart Data Model, and the entity takes its type from it.

```json5
scope: "{% if entity.servicePath and entity.servicePath is matching(pat='^(/[A-Za-z][A-Za-z0-9_]*)+$') %}{{ entity.servicePath }}{% endif %}",
```

A service path is written as the entity's scope only when every level starts with a letter, as a scope's levels must (clause 4.18): an entity with a scope that is no legal scope is not written, and the path `/` gives no scope at all. Heidelberg's stations are in `/main/barani`, which becomes their scope. Porto's broker serves no service path, so its stations get none.

```json5
name: { value: "{{ attributes.name.value | percent_decode }}" },
```

Orion refuses characters such as `<` and `>` in a value, so some producers percent-encode text before they store it. One of Porto's stations is named `SMPC%20Porto`. [`percent_decode`](https://vela-tools.github.io/cassiopeia/docs/guides/templates#percent-decoding) gives back the text it encodes, and leaves text without an encoding, such as `Pólo Asprela`, as it is.

```json5
location: {
    type: "GeoProperty",
    value: "{{ attributes.location.geometry }}",
},
dateObserved: {
    value: "{{ attributes.dateObserved.value }}",
    valueType: "DateTime",
},
```

The location is the record's geometry. Heidelberg types `dateObserved` as `Text` on 23 of its 25 stations and Porto as `DateTime`; `valueType: "DateTime"` reads either as a time and writes it in UTC.

```json5
temperature: {
    value: "{{ attributes.temperature.value }}",
    observedAt: "{{ attributes.dateObserved.value }}",
    unitCode: "{{ attributes.temperature.metadata.unitCode.value }}",
},
```

`atmosphericPressure` is written the same way. Each reading is observed at `dateObserved` (clause 4.8). Heidelberg's `dateObserved` also carries `timestamp` metadata, but on the stations that still report it lags the value by months: the station at Universitätsplatz served the value `2026-12-09T12:06:43.121Z` with a `timestamp` of `2026-06-23T14:47:45.783Z`. So the mapping reads the value. `unitCode` comes from the attribute's metadata (clause 4.5.2): Heidelberg names `CEL` for degrees Celsius and `A97` for hectopascal, Porto names no unit, and on Porto's stations the reference resolves to nothing, so no `unitCode` is written. `relativeHumidity` is left out: Porto serves it as a fraction and Heidelberg as a percentage, and the model allows no value above 1.

```json5
expiresAt: "{{ entity.dateExpires }}",
```

Porto serves some stations as transient entities, which its broker removes a day after their last update. `expiresAt` carries that time over (clause 4.22), so an NGSI-LD broker the entities are written to drops a station when Porto does. A station without `dateExpires` gets no `expiresAt`.

## Run it

With `HEIDELBERG_BARANI_API_KEY` exported in the same shell:

```bash
cassiopeia map \
    --manifest manifest.json5
```

The same run in a container mounts this directory at `/data` and makes it the working directory, so the paths do not change. For Podman, replace `docker` with `podman` and drop the `--user` line: rootless Podman already maps the container's root to your user. `--env HEIDELBERG_BARANI_API_KEY` names the variable without a value, which hands the container the value from your shell, so the key never appears on the command line.

```bash
docker run --rm \
    --user "$(id -u):$(id -g)" \
    --env HEIDELBERG_BARANI_API_KEY \
    --volume "$PWD:/data" \
    --volume "$HOME/.cache/cassiopeia-examples/schemas:/var/lib/cassiopeia/schemas" \
    --workdir /data \
    ghcr.io/vela-tools/cassiopeia:v1.4.0 \
    map \
    --manifest manifest.json5
```

From the repository root, the runner runs the mapping and checks the output in one step. It reads `HEIDELBERG_BARANI_API_KEY` from its own environment:

```bash
cargo run -- run 52
cargo run -- run 52 --runtime docker
```

The run reads both brokers in under two seconds and writes `out/WeatherObserved.jsonld`, with the one warning above. When this was written it held 38 entities, 13 of Porto's stations and 25 of Heidelberg's, each carrying the `@context` of the model's repository.

## Read the result

On 9 December 2026 the run wrote Porto's station on the Asprela campus, the one the city's catalogue names, as:

```json
{
    "@context": "https://raw.githubusercontent.com/smart-data-models/dataModel.Weather/master/context.jsonld",
    "id": "urn:ngsi-ld:WeatherObserved:porto:weather:ubiwhere:5b87a6eb0dde591949bb8b5e",
    "type": "WeatherObserved",
    "name": {
        "type": "Property",
        "value": "Pólo Asprela"
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                -8.605194,
                41.180222
            ]
        }
    },
    "dateObserved": {
        "type": "Property",
        "value": "2026-12-09T12:10:00Z",
        "valueType": "DateTime"
    },
    "temperature": {
        "type": "Property",
        "value": 14.1,
        "observedAt": "2026-12-09T12:10:00Z"
    },
    "atmosphericPressure": {
        "type": "Property",
        "value": 1031.6,
        "observedAt": "2026-12-09T12:10:00Z"
    }
}
```

Its id is the id Porto serves, kept because it starts with `urn:ngsi-ld:`. It has no `scope` and no `unitCode`, since Porto serves neither a service path nor units. Porto's broker writes its times in whole seconds as `12:10:00.00Z`, and `valueType` writes them as `12:10:00Z`. The station Porto serves as `SMPC%20Porto` was written with the name `SMPC Porto`, and with the `expiresAt` `2026-12-10T12:16:25Z`, a day after its last update.

The Heidelberg station of [the record shape](#the-record-shape) was written as:

```json
{
    "@context": "https://raw.githubusercontent.com/smart-data-models/dataModel.Weather/master/context.jsonld",
    "id": "urn:ngsi-ld:WeatherObserved:urn:ngsiv2:WeatherObserved:DE_Heidelberg_69120_34",
    "type": "WeatherObserved",
    "scope": "/main/barani",
    "name": {
        "type": "Property",
        "value": "MeteoHelix_09_Neuenheim_Bürgeramt"
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                8.690552234,
                49.414989802
            ]
        }
    },
    "dateObserved": {
        "type": "Property",
        "value": "2023-05-08T08:16:59.195Z",
        "valueType": "DateTime"
    },
    "temperature": {
        "type": "Property",
        "value": 104.7,
        "observedAt": "2023-05-08T08:16:59.195Z",
        "unitCode": "CEL"
    },
    "atmosphericPressure": {
        "type": "Property",
        "value": 1319.15,
        "observedAt": "2023-05-08T08:16:59.195Z",
        "unitCode": "A97"
    }
}
```

Its NGSI-v2 id, `urn:ngsiv2:WeatherObserved:DE_Heidelberg_69120_34`, does not start with `urn:ngsi-ld:`, so it is wrapped. The colons inside it stay as they are, because a URI admits `:` in a path segment unencoded, and the result is still a valid URN. The service path became the scope, and the units came from the metadata.

The station also shows what a current read is: the broker's state as it stands. This one last reported on 8 May 2023, and the broker still holds what it sent then, 104.7 °C and 1319.15 hPa, values no weather in Heidelberg produces. The model's schema bounds neither, so the entity is valid, and the mapping writes what the broker holds. Of the other 24 stations, 18 had reported within half an hour of the run, those with a thermometer at between -0.2 and 1 °C, and three serve the same 104.7 °C as this one.

What this example does not show is as much a part of it. It reads every station in every run, where [example 53](../53-ngsi-v2-broker-mirror/example.md) reads only the entities that changed, and its mapping is written by hand, where [example 54](../54-ngsi-v2-scaffolded-mappings/example.md) starts from the mappings Cassiopeia writes for a broker. Neither broker's data calls for some of the forms a mapping of NGSI-v2 records can take: an observed time read from `TimeInstant` or `timestamp` metadata, which Heidelberg's stations carry but which lags their readings, an attribute whose name is no NGSI-LD name, read by brackets, and a Relationship. [Mapping an NGSI-v2 record](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#mapping-an-ngsi-v2-record) gives each of them.
