# Mirroring an NGSI-v2 broker into an NGSI-LD broker

A city that keeps its sensors in an NGSI-v2 broker and has to offer them in NGSI-LD needs a mirror: a second broker that holds the same entities in NGSI-LD and follows the first as it changes. This example mirrors the air quality and noise stations of Porto's NGSI-v2 broker into a local NGSI-LD broker, a cycle every five minutes. The read is incremental: the first cycle reads every station, and each later one only the stations modified since. [Example 52](../52-ngsi-v2-current-read/example.md) read the same broker's weather stations once, whole, and showed the record and the mapping; this one shows the cursor that keeps a read's place between cycles, and what a mirror does not do.

## Get the data

The source is Porto's broker, run by Associação Porto Digital for the City of Porto at the API root `https://broker.fiware.urbanplatform.portodigital.pt/v2`, read without a key. The city's open data portal publishes its stations as two datasets, [Registos de qualidade do ar (rede de sensores da Porto Digital)](https://dadosabertos.cm-porto.pt/dataset/urban-platform-air-quality) and [Registos de monitorização de ruído (rede sensores da Porto Digital)](https://dadosabertos.cm-porto.pt/dataset/urban-platform-noise-level), both under CC0 1.0. The stations that still report do so every quarter of an hour for air quality and five to twenty minutes apart for noise, so most cycles five minutes apart have something to read.

List what the broker holds for the two types:

```bash
cassiopeia ngsi-v2 types https://broker.fiware.urbanplatform.portodigital.pt/v2
```

The broker listed 18 types when this was written. These are the rows of the two this example reads:

```text
type                                 entities  attribute                  attribute types
AirQualityObserved                   13        co                         Number
AirQualityObserved                   13        dateObserved               DateTime, StructuredValue, Text
AirQualityObserved                   13        location                   StructuredValue, geo:json
AirQualityObserved                   13        name                       StructuredValue, Text
AirQualityObserved                   13        no2                        Number
AirQualityObserved                   13        o3                         Number
AirQualityObserved                   13        pm1                        Number
AirQualityObserved                   13        pm10                       Number
AirQualityObserved                   13        pm25                       Number
AirQualityObserved                   13        temperature                None, Number, StructuredValue
NoiseLevelObserved                   17        LAeq                       Number
NoiseLevelObserved                   17        dateObserved               DateTime, StructuredValue, Text
NoiseLevelObserved                   17        dateObservedFrom           DateTime, Text
NoiseLevelObserved                   17        dateObservedTo             DateTime, Text
NoiseLevelObserved                   17        location                   StructuredValue, geo:json
NoiseLevelObserved                   17        name                       StructuredValue, Text
```

The air quality station of the Asprela campus, which the city's catalogue names, as the broker serves it:

```bash
curl 'https://broker.fiware.urbanplatform.portodigital.pt/v2/entities/urn:ngsi-ld:AirQualityObserved:porto:environment:ubiwhere:5b97a1bde521e3053085c08c'
```

```json
{
    "id": "urn:ngsi-ld:AirQualityObserved:porto:environment:ubiwhere:5b97a1bde521e3053085c08c",
    "type": "AirQualityObserved",
    "co": { "type": "Number", "value": 321.4, "metadata": {} },
    "dateObserved": { "type": "DateTime", "value": "2026-12-09T12:15:00.00Z", "metadata": {} },
    "location": {
        "type": "geo:json",
        "value": { "type": "Point", "coordinates": [-8.605194, 41.180222] },
        "metadata": {}
    },
    "name": { "type": "Text", "value": "Pólo Asprela", "metadata": {} },
    "no2": { "type": "Number", "value": 26, "metadata": {} },
    "o3": { "type": "Number", "value": 43.9, "metadata": {} },
    "pm1": { "type": "Number", "value": 2, "metadata": {} },
    "pm10": { "type": "Number", "value": 32, "metadata": {} },
    "pm25": { "type": "Number", "value": 17, "metadata": {} }
}
```

That was its reading of 12:15 UTC on 9 December 2026. The record a read gives the mapping has the shape [example 52](../52-ngsi-v2-current-read/example.md#the-record-shape) shows. A station serves only what it measures: Asprela serves five pollutants and `pm1`, some stations fewer, and one nothing but its location and a `dateObserved` of 2023. Three of the stations serve their `geo:json` location with a `crs` member beside `type` and `coordinates`, `{"type":"name","properties":{"name":"EPSG:4326"}}`, a member the GeoJSON of RFC 7946 no longer defines.

## Get the schema

`AirQualityObserved` and `NoiseLevelObserved` are published Smart Data Models. Download the catalog once, so both validation and the models' `@context` can be resolved:

```bash
cassiopeia sdm download
```

## Start the broker

The [docker-compose.yaml](docker-compose.yaml) starts the destination, [Andromeda](https://andromeda.skvarc.com), an NGSI-LD broker, and the PostgreSQL server that holds its data. Andromeda serves the NGSI-LD API on port 1056. The database publishes no port, so only the broker can reach it, and the file can give it a fixed password. Start it and wait for it to become healthy:

```bash
docker compose up -d
```

## The mappings

Each type has a mapping of its own, written by hand. `air-quality-observed.json5` binds `AirQualityObserved`:

```json5
id: "{% if entity.id is starting_with(pat='urn:ngsi-ld:') %}{{ entity.id | safe }}{% else %}urn:ngsi-ld:AirQualityObserved:{{ entity.id }}{% endif %}",
dataModel: "dataModel.Environment/AirQualityObserved",
scope: "{% if entity.servicePath and entity.servicePath is matching(pat='^(/[A-Za-z][A-Za-z0-9_]*)+$') %}{{ entity.servicePath }}{% endif %}",
name: { value: "{{ attributes.name.value }}" },
location: {
    type: "GeoProperty",
    value: "{{ attributes.location.geometry }}",
},
dateObserved: {
    value: "{{ attributes.dateObserved.value }}",
    valueType: "DateTime",
},
no2: {
    value: "{{ attributes.no2.value }}",
    observedAt: "{{ attributes.dateObserved.value }}",
},
```

The id and the scope are example 52's: Porto's ids are in the `urn:ngsi-ld:` namespace and are kept, and its broker serves no service path, so no station gets a scope. `o3`, `pm10`, `pm25` and `co` are written as `no2` is. A reference to an attribute the record lacks resolves to nothing, so each pollutant is written where the station serves it, and left out where it does not. Each reading was observed at `dateObserved` (ETSI GS CIM 009 v1.9.1, clause 4.8). `noise-level-observed.json5` binds `NoiseLevelObserved` the same way, with the period a noise level is averaged over and the level itself:

```json5
dateObservedFrom: {
    value: "{{ attributes.dateObservedFrom.value }}",
    valueType: "DateTime",
},
dateObservedTo: {
    value: "{{ attributes.dateObservedTo.value }}",
    valueType: "DateTime",
},
LAeq: {
    value: "{{ attributes.LAeq.value }}",
    observedAt: "{{ attributes.dateObservedTo.value }}",
},
```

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
                    collection: "AirQualityObserved",
                    mapping: "air-quality-observed.json5",
                },
                {
                    collection: "NoiseLevelObserved",
                    mapping: "noise-level-observed.json5",
                },
            ],
            ngsiV2: {
                read: {
                    incremental: {
                        cursor: "porto-environment",
                    },
                },
            },
        },
    ],
    output: {
        target: "context-broker",
        url: "http://localhost:1056/",
        operation: "upsert",
        upsertMode: "replace",
        context: "default",
        validation: {
            mode: "fail-when-schema",
        },
    },
    schedule: {
        mode: "every",
        value: "5m",
        retry: {
            maxAttempts: 3,
            backoff: "30s",
        },
    },
}
```

- `mappings` routes each entity to the mapping of its type, and the read asks the broker for the two types it names, so every request sends `type=AirQualityObserved,NoiseLevelObserved`.

- `read: { incremental: { cursor: "porto-environment" } }` makes the read incremental. Each cycle asks the broker only for the entities modified since the last successful cycle, by the builtin `dateModified` the broker keeps for every entity, and the cursor `porto-environment` keeps how far the read got. Without `initial`, a cursor without a position reads every selected entity once.
- Porto keeps its entities in its default tenant and the service path `/`, so the block names neither a `tenant` nor `servicePaths`, and the read takes the default tenant and every path. A broker that keeps its entities in a tenant is read with `tenant: "smartcity"`, sent as `Fiware-Service`, and a read narrows to some service paths with `servicePaths: ["/Madrid/#"]`, sent as `Fiware-ServicePath`. The cursor records the selection it was read with, the service paths and the types among it, and a changed selection starts the read again. [Reading a broker](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#reading-a-broker) and [Reading what changed](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#reading-what-changed) give every setting.
- The output names no `tenant`, so it writes the destination's default tenant. The input's tenant is not the output's: a read of a tenant writes wherever the output says.
- `operation: "upsert"` with `upsertMode: "replace"`, the default operation, replaces each entity whole. A changed station is read whole, in its last state, so an attribute the source removed is removed at the destination too. `upsertMode: "update"` or `merge` would keep it there.
- `schedule` runs a cycle every five minutes, and `retry` asks a failed cycle again, up to three times. Each attempt reads from the same position, so a retried cycle reads the same stations.

## An older broker

Porto's broker is an Orion 2.3.0, as its `/version` says. Every request of a read sends `options=skipForwarding`, which keeps it to the broker's own entities and away from the context providers registered with it, and Orion knows the option only since 3.1.0. Porto's broker answers it with `400` and `{"error":"BadRequest","description":"Invalid value for URI param /options/"}`. The read then asks whether the broker holds a registration, with `GET /v2/registrations?limit=1`, finds none, and reads without the option, which then gives exactly what it would have given. It asks once more after the read, so a registration made meanwhile stops the cycle before anything is written. That is three requests more per cycle than a newer broker costs, and nothing to set. [Brokers older than Orion 3.1.0](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#brokers-older-than-orion-310) gives the whole of it.

The broker is older than Orion 3.11.0 as well, so it serves no service path, and every cycle warns once that the stations are identified by their id and type alone, as [example 52](../52-ngsi-v2-current-read/example.md#the-manifest) shows. Older than Orion 2.5.0, it also keeps its times in whole seconds, as `12:15:00.00Z`, so the read cuts the range of every cycle to whole seconds too, as [Reading what changed](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#reading-what-changed) explains.

## Run it

```bash
cassiopeia map \
    --manifest manifest.json5
```

The same run in a container mounts this directory at `/data` and makes it the working directory, so the paths do not change. For Podman, replace `docker` with `podman` and drop the `--user` line: rootless Podman already maps the container's root to your user. `--network host` lets the container reach the broker at `localhost:1056`. The cursors volume is explained under [Where the cursor lives](#where-the-cursor-lives).

```bash
docker run --rm \
    --user "$(id -u):$(id -g)" \
    --network host \
    --volume "$PWD:/data" \
    --volume "$HOME/.cache/cassiopeia-examples/schemas:/var/lib/cassiopeia/schemas" \
    --volume "$HOME/.cache/cassiopeia-examples/cursors:/var/lib/cassiopeia/cursors" \
    --workdir /data \
    ghcr.io/vela-tools/cassiopeia:v1.4.0 \
    map \
    --manifest manifest.json5
```

From the repository root, the runner starts the broker, runs two cycles, stops the run, checks the broker, and takes the broker down:

```bash
cargo run -- run 53
cargo run -- run 53 --runtime docker
```

The run never ends on its own. A cursor command fails while a job holds the cursor, so to follow the cycles below, stop the run with Ctrl+C once a cycle has completed, and start it again for the next one.

## The first cycle

The first cycle fires as soon as the run starts. The cursor has no position yet, so it reads every station of the two types. At 12:39 UTC on 9 December 2026 that was 30 entities, 13 air quality and 17 noise stations, and it wrote all of them:

```text
Run summary
  input records              30  fragments created          30
  unique entities            30  entities written           30
  errors                      0  warnings                    1
```

The one warning is the service path's, from [An older broker](#an-older-broker). The cycle then reports itself, in local time, and Ctrl+C ends the schedule:

```text
✓ [13:39:05] #00001 completed (1.52s)
• Schedule finished (total 3.8s)
```

Ask the destination for the Asprela station. The query carries the models' context, so the broker writes the attribute names short:

```bash
curl "http://localhost:1056/ngsi-ld/v1/entities/urn:ngsi-ld:AirQualityObserved:porto:environment:ubiwhere:5b97a1bde521e3053085c08c" \
    -H 'Link: <https://raw.githubusercontent.com/smart-data-models/dataModel.Environment/master/context.jsonld>; rel="http://www.w3.org/ns/json-ld#context"; type="application/ld+json"'
```

```json
{
    "id": "urn:ngsi-ld:AirQualityObserved:porto:environment:ubiwhere:5b97a1bde521e3053085c08c",
    "type": "AirQualityObserved",
    "co": {
        "type": "Property",
        "value": 471.4,
        "observedAt": "2026-12-09T12:30:00Z"
    },
    "dateObserved": {
        "type": "Property",
        "value": "2026-12-09T12:30:00Z",
        "valueType": "DateTime"
    },
    "name": {
        "type": "Property",
        "value": "Pólo Asprela"
    },
    "no2": {
        "type": "Property",
        "value": 33.4,
        "observedAt": "2026-12-09T12:30:00Z"
    },
    "o3": {
        "type": "Property",
        "value": 39.9,
        "observedAt": "2026-12-09T12:30:00Z"
    },
    "pm10": {
        "type": "Property",
        "value": 33,
        "observedAt": "2026-12-09T12:30:00Z"
    },
    "pm25": {
        "type": "Property",
        "value": 18,
        "observedAt": "2026-12-09T12:30:00Z"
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
    }
}
```

The station had reported its reading of 12:30 since [the request above](#get-the-data). `pm1` is not there, since the model has no such attribute and the mapping does not write it. The same query by type, `?type=AirQualityObserved&count=true`, counts 13 in the `NGSILD-Results-Count` header, and `?type=NoiseLevelObserved&count=true` 17. The three stations whose location carries a `crs` member were written like the others: Andromeda holds the location of `urn:ngsi-ld:AirQualityObserved:porto:environment:ubiwhere:5adf39366f555a4514e7ea54` as `{"type":"Point","coordinates":[-8.684325,41.1735278]}`, a GeoJSON geometry (RFC 7946, clause 3.1).

With the run stopped, the cursor shows where the next cycle starts:

```bash
cassiopeia ngsi-v2 cursor show porto-environment
```

```text
api root: https://broker.fiware.urbanplatform.portodigital.pt/v2
tenant: -
selection: {"types":["AirQualityObserved","NoiseLevelObserved"]}
high-water mark: 2026-12-09T12:35:01Z
seen: 4
```

The tenant is `-`, the default tenant, and the selection is the two types, the only part of a selection this input names. The high-water mark is the latest `dateModified` among the entities written: the four air quality stations that report had last done so at 12:35. `seen` counts the entities written whose `dateModified` is at or after a minute before the mark, the default `lookback`. A late change stamped inside that minute is still read, and an entity found there unchanged is dropped as already written.

## The next cycle

Start the run again five minutes or more later. Its first cycle reads from the cursor's position: the entities modified from a minute before the mark, 12:34:01, up to the start of the cycle. At 12:48 UTC that was the four air quality stations, unchanged since 12:35 and dropped as seen, and nine noise stations, which had reported between 12:42 and 12:45. It wrote the nine:

```text
Run summary
  input records               9  fragments created           9
  unique entities             9  entities written            9
  errors                      0  warnings                    1
```

```text
✓ [13:48:04] #00001 completed (2.22s)
• Schedule finished (total 3.3s)
```

The destination's Asprela noise station now holds its reading of 12:40, and the air quality station still its reading of 12:30, which is still Porto's latest. The cursor has moved on:

```text
api root: https://broker.fiware.urbanplatform.portodigital.pt/v2
tenant: -
selection: {"types":["AirQualityObserved","NoiseLevelObserved"]}
high-water mark: 2026-12-09T12:45:03Z
seen: 1
```

The mark is the latest of the nine noise stations, and only that one is within the minute before it. The air quality stations report every quarter of an hour and the noise stations five to twenty minutes apart, so a cycle five minutes after another writes a few stations or none. In the runner's run of the same day, the second cycle wrote the four air quality stations that had reported at 12:35, and no noise station.

## What a mirror does not do

A read sees only the entities the broker holds when it reads. An entity the source deletes is in no later answer, so it stays in the destination: Cassiopeia removes nothing. Porto's transient weather stations, which [example 52](../52-ngsi-v2-current-read/example.md) reads, are the case in point: the broker removes such a station a day after its last update, and only a mapping that writes its `dateExpires` as the entity's `expiresAt` lets the destination drop it as well. An entity changed several times between two cycles is read once, in its last state, so the destination never sees the states in between. Neither can be shown here, since this example cannot change Porto's broker. [Reading a broker](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#reading-a-broker) says what a read delivers.

## Start again

With the run stopped, a reset makes the next cycle read every station again:

```bash
cassiopeia ngsi-v2 cursor reset porto-environment
```

```text
porto-environment.redb
reset · cursor store
```

The reset names the store it changed. It removes the position and keeps the API root, the tenant and the selection, so `cursor show` then prints `-` for the high-water mark and `0` seen. The next cycle reads all 30 stations, as the first one did, and writes them again; an upsert that replaces writes the same state once more. `--to` sets the mark to an instant or a span before now instead, as in `cassiopeia ngsi-v2 cursor reset porto-environment --to 1h`, and the next cycle then reads what changed since. [Inspect and reset cursors](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#inspect-and-reset-cursors) gives both.

## Where the cursor lives

Cursors live in the folder that the `cursors.folder` setting names, `CASSIOPEIA_CURSORS__FOLDER` in the environment. It defaults to `cursors` under Cassiopeia's data directory. In the container that is `/var/lib/cassiopeia/cursors`, which belongs to `root`: a container run as your own user, with `--user`, cannot write it, and `--rm` would remove it with the container anyway. The command above therefore mounts `$HOME/.cache/cassiopeia-examples/cursors` over it, so the cursor is written as your user and outlives the container. [Persisting cursors](https://vela-tools.github.io/cassiopeia/docs/reference/docker#persisting-cursors) covers keeping the folder on a volume.

A cursor outlives the run, so a cursor left by an earlier run decides where the first cycle of the next one starts: it reads only what changed since. The air quality stations report every quarter of an hour and the noise stations five to twenty minutes apart, so a run started within twenty minutes of the last one can find few stations to write, and a destination started empty then holds only those. The runner's checks expect at least 3 air quality and 6 noise stations, which a run started that soon can miss. Reset the cursor first to have the first cycle read every station. A cursor records the API root and the tenant it was read from, so a cursor of the same name kept there for another broker or tenant stops the run with `run-cursor-unusable` rather than reading from a position that means nothing there.

When you are done, stop the broker and discard its data:

```bash
docker compose down -v
```
