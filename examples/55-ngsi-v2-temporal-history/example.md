# Keeping the history of an NGSI-v2 broker in an NGSI-LD broker

> [!WARNING]
> At the time of the v1.4.0 release, in December 2026, Porto's noise stations had served no new reading since 07:33 UTC on 13 December 2026: the broker still answered, but no station's `dateModified` moved. The first cycle reads back one hour, so until the stations report again a run sends nothing to the broker and the runner's check of its entities fails, and the output quoted on this page is that of an earlier run. Once the stations report again, the example runs as written.

[Example 53](../53-ngsi-v2-broker-mirror/example.md) mirrors Porto's stations into an NGSI-LD broker's current state, where each reading replaces the one before. The NGSI-v2 broker keeps no history either, so a city that wants to know how loud a street was at three in the morning a week ago needs every reading kept somewhere. This example reads Porto's noise stations incrementally, a cycle every five minutes, and sends each station that changed to the temporal API of a local NGSI-LD broker, which keeps every reading as one more instance of its attribute (ETSI GS CIM 009 v1.9.1, clause 5.6.11). On the way it narrows the read with `q`, the broker's own query language, and picks which of a record's times a reading is kept at.

## Get the data

The source is Porto's broker, run by Associação Porto Digital for the City of Porto at the API root `https://broker.fiware.urbanplatform.portodigital.pt/v2`, read without a key. The city's open data portal publishes its noise stations as the dataset [Registos de monitorização de ruído (rede sensores da Porto Digital)](https://dadosabertos.cm-porto.pt/dataset/urban-platform-noise-level), under CC0 1.0.

Asked with `options=count`, the broker gives the number of entities a query selects in its `Fiware-Total-Count` header:

```bash
curl -sS -o /dev/null -D - 'https://broker.fiware.urbanplatform.portodigital.pt/v2/entities?type=NoiseLevelObserved&options=count&limit=1'
```

Among the headers it printed on 9 December 2026 was `Fiware-Total-Count: 17`. Not all of them still report. `q` narrows a query with the Simple Query Language: the statement `name` holds for an entity that has an attribute called `name`, and `!name` for one that has none (Orion's API specification, "Simple Query Language"):

```bash
curl -sS -o /dev/null -D - 'https://broker.fiware.urbanplatform.portodigital.pt/v2/entities?type=NoiseLevelObserved&q=name&options=count&limit=1'
curl -sS -o /dev/null -D - 'https://broker.fiware.urbanplatform.portodigital.pt/v2/entities?type=NoiseLevelObserved&q=!name&options=count&limit=1'
```

```text
Fiware-Total-Count: 10
Fiware-Total-Count: 7
```

The 10 stations with a name are the ones the city still runs: nine reported every five to ten minutes, and the tenth, Marquês, last on 17 November 2026. The seven without a name last reported between August 2022 and June 2026. The broker keeps them, and a history of them would hold nothing new, so the example reads the stations `name` keeps.

## Get the schema

`NoiseLevelObserved` is a published Smart Data Model. Download the catalog once, so both validation and the model's `@context` can be resolved:

```bash
cassiopeia sdm download
```

## Start the broker

The [docker-compose.yaml](docker-compose.yaml) is example 53's. It starts the destination, [Andromeda](https://andromeda.skvarc.com), an NGSI-LD broker, and the PostgreSQL server that holds its data, with PostGIS and TimescaleDB. Andromeda serves the NGSI-LD API, its temporal endpoints included, on port 1056. The database publishes no port, so only the broker can reach it, and the file can give it a fixed password. Start it and wait for it to become healthy:

```bash
docker compose up -d
```

## The selection

```json5
ngsiV2: {
    q: "name",
    read: {
        incremental: {
            cursor: "porto-noise-history",
            initial: "1h",
        },
    },
},
```

`q` is the broker's language, not Cassiopeia's, and Cassiopeia passes it as written: it never checks or rewrites the expression, and a `q` the broker cannot read is answered `400`, which fails the input in its first cycle with the broker's own description. An incremental read adds two statements of its own, the range of modification times a cycle reads, `dateModified>={start}` and `dateModified<{end}`, and joins them to the end of `q` with `;`, which the broker reads as "all of these hold". Porto's broker is an Orion 2.3.0, and reads the joined expression. After the run below, the cursor's high-water mark was 13:42:02, and a cycle started at 13:42:29 UTC would have asked for the named stations modified from a minute before the mark until then. The same query by hand:

```bash
curl -sS -G -o /dev/null -D - 'https://broker.fiware.urbanplatform.portodigital.pt/v2/entities' \
    --data-urlencode 'type=NoiseLevelObserved' \
    --data-urlencode 'q=name;dateModified>=2026-12-09T13:41:02Z;dateModified<2026-12-09T13:42:29Z' \
    --data-urlencode 'options=count'
```

It counted `Fiware-Total-Count: 8`. Five of the eight were stations the run's second cycle had written with the same modification time, which a cycle drops as already written, and the other three had reported since. [Reading what changed](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#reading-what-changed) gives the range, the lookback and the seen entities.

A cursor records the selection it was read with, `q` among it, since a position read with one expression means nothing for another:

```bash
cassiopeia ngsi-v2 cursor show porto-noise-history
```

```text
api root: https://broker.fiware.urbanplatform.portodigital.pt/v2
tenant: -
selection: {"q":"name","types":["NoiseLevelObserved"]}
high-water mark: 2026-12-09T13:42:02Z
seen: 5
```

A manifest that changes `q` keeps its cursor, and its next cycle starts the read again from `initial`, with a `collect-cursor-selection-changed` warning. `initial: "1h"` is where a cursor without a position starts: the stations modified in the hour before the first cycle, which every station that still reports is, and Marquês is not. An input that writes to the temporal API sets one because a read that starts again sends each station it reads once more, and the temporal API stores that reading a second time: `initial` bounds it to the stations of the last hour.

## Which time

A reading kept as history is kept at its `observedAt`, the time it was observed (clause 4.8), and an NGSI-v2 record offers three times for it. The Asprela station's last reading, with the times the broker keeps for it:

```bash
curl 'https://broker.fiware.urbanplatform.portodigital.pt/v2/entities/urn:ngsi-ld:NoiseLevelObserved:porto:noise:ubiwhere:5b86727f0dde591949ba500b?attrs=dateModified,LAeq,dateObservedFrom,dateObservedTo&metadata=dateModified'
```

```json
{
    "id": "urn:ngsi-ld:NoiseLevelObserved:porto:noise:ubiwhere:5b86727f0dde591949ba500b",
    "type": "NoiseLevelObserved",
    "dateModified": { "type": "DateTime", "value": "2026-12-09T13:42:03.00Z", "metadata": {} },
    "LAeq": {
        "type": "Number",
        "value": 69,
        "metadata": { "dateModified": { "type": "DateTime", "value": "2026-12-09T13:42:03.00Z" } }
    },
    "dateObservedFrom": {
        "type": "DateTime",
        "value": "2026-12-09T13:35:00.00Z",
        "metadata": { "dateModified": { "type": "DateTime", "value": "2026-12-09T13:42:03.00Z" } }
    },
    "dateObservedTo": {
        "type": "DateTime",
        "value": "2026-12-09T13:40:00.00Z",
        "metadata": { "dateModified": { "type": "DateTime", "value": "2026-12-09T13:42:03.00Z" } }
    }
}
```

That was the reading of 13:40 UTC, 69 dB, served at 13:43 UTC on 9 December 2026.

- The entity's `dateModified`, 13:42:03, is when the broker last stored any attribute of the station. It moves with whatever changes, so every attribute stamped with it would carry the time of another attribute's change.
- `LAeq`'s own `dateModified` metadata, 13:42:03 as well, is when the broker stored this value. A read asks for it on every attribute, and [Reading what changed](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#reading-what-changed) makes it a temporal mirror's time when the producer gives none. Porto's stations send their readings a minute to five after the period ends, and the broker rewrites every attribute of a station with each reading, so here it equals the entity's.
- `dateObservedTo`, 13:40:00, is the end of the five minutes, from 13:35 to 13:40, that the level was averaged over: the producer's own time.

The mapping keeps each reading at `dateObservedTo`. A history kept at the broker's times would place every reading a few minutes late, by a lag that differs from one reading to the next:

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

[noise-level-observed.json5](noise-level-observed.json5) is example 53's mapping, unchanged but for the comment on `LAeq`, and [example 53](../53-ngsi-v2-broker-mirror/example.md#the-mappings) explains its other lines. `LAeq` is the only attribute with an `observedAt`.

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
                    collection: "NoiseLevelObserved",
                    mapping: "noise-level-observed.json5",
                },
            ],
            ngsiV2: {
                q: "name",
                read: {
                    incremental: {
                        cursor: "porto-noise-history",
                        initial: "1h",
                    },
                },
            },
        },
    ],
    output: {
        target: "context-broker",
        url: "http://localhost:1056/",
        operation: "temporal",
        atomicity: "atomic",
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

- `operation: "temporal"` sends each station to the broker's temporal API, `/ngsi-ld/v1/temporal/entities`, one entity per request, and the broker adds each attribute's value as one more instance. Example 53's `upsert` replaces the station instead.
- The read must be incremental. A scheduled current read into the temporal API is refused when the run is built: every cycle would send every station again, changed or not, and the history would hold each reading once per cycle. An incremental read sends a station only when it changed since the last successful cycle, so each reading is stored once.
- `atomicity: "atomic"` holds a cycle back until it has been read, mapped and validated whole, then delivers it, and the cursor moves only once the whole cycle has succeeded. A cycle that fails sends nothing and moves nothing, and the next cycle sends its readings once. With `atomicity: "streaming"`, a failed cycle may already have sent some stations, and the next cycle sends them again, as a second instance of the same reading.
- `schedule` runs a cycle every five minutes, no less often than the stations report. An incremental read gets each station in its last state, so a reading the broker replaces between two cycles is never read, and a schedule slower than its stations loses readings. `retry` asks a failed cycle again, up to three times, from the same position.

## Run it

```bash
cassiopeia map \
    --manifest manifest.json5
```

The same run in a container mounts this directory at `/data` and makes it the working directory, so the paths do not change. For Podman, replace `docker` with `podman` and drop the `--user` line: rootless Podman already maps the container's root to your user. `--network host` lets the container reach the broker at `localhost:1056`. The cursors volume keeps the cursor as your user and beyond the container, as [example 53](../53-ngsi-v2-broker-mirror/example.md#where-the-cursor-lives) explains.

```bash
docker run --rm \
    --user "$(id -u):$(id -g)" \
    --network host \
    --volume "$PWD:/data" \
    --volume "$HOME/.cache/cassiopeia-examples/schemas:/var/lib/cassiopeia/schemas" \
    --volume "$HOME/.cache/cassiopeia-examples/cursors:/var/lib/cassiopeia/cursors" \
    --workdir /data \
    ghcr.io/vela-tools/cassiopeia:v1.3.1 \
    map \
    --manifest manifest.json5
```

From the repository root, the runner starts the broker, runs two cycles, stops the run, checks the broker, and takes the broker down:

```bash
cargo run -- run 55
cargo run -- run 55 --runtime docker
```

The run never ends on its own; stop it with Ctrl+C. The first cycle fires as soon as the run starts. At 13:37 UTC on 9 December 2026 the cursor had no position, so the cycle read the named stations modified in the hour before, nine of them, and wrote all nine:

```text
Run summary
  input records               9  fragments created           9
  unique entities             9  entities written            9
  errors                      0  warnings                    1
```

```text
✓ [14:37:00] #00001 completed (1.86s)
```

The warning is the service path's, which [example 53](../53-ngsi-v2-broker-mirror/example.md#an-older-broker) explains, and the cycle reports itself in local time. The second cycle, five minutes later, read the five stations that had reported since:

```text
Run summary
  input records               5  fragments created           5
  unique entities             5  entities written            5
  errors                      0  warnings                    1
```

```text
✓ [14:42:05] #00002 completed (1.74s)
• Schedule finished (total 310.5s)
```

The runner's checks expect at least 8 stations at the destination after the two cycles. A cursor outlives the run, so a cursor left by an earlier run makes the first cycle read only the stations modified since. A run started within twenty minutes of the last one can therefore find fewer, and a destination started empty then holds only those. Reset the cursor first to have the first cycle read every station of the last hour:

```bash
cassiopeia ngsi-v2 cursor reset porto-noise-history
```

## Read the history

Ask the destination's temporal API for the Asprela station. The query carries the model's context, so the broker writes the attribute names short:

```bash
curl "http://localhost:1056/ngsi-ld/v1/temporal/entities/urn:ngsi-ld:NoiseLevelObserved:porto:noise:ubiwhere:5b86727f0dde591949ba500b" \
    -H 'Link: <https://raw.githubusercontent.com/smart-data-models/dataModel.Environment/master/context.jsonld>; rel="http://www.w3.org/ns/json-ld#context"; type="application/ld+json"'
```

After the two cycles, Andromeda answered:

```json
{
    "id": "urn:ngsi-ld:NoiseLevelObserved:porto:noise:ubiwhere:5b86727f0dde591949ba500b",
    "type": "NoiseLevelObserved",
    "LAeq": [
        {
            "type": "Property",
            "value": 68.9,
            "instanceId": "urn:ngsi-ld:attribute:instance:01a25b05-8e5b-7374-bab4-4d6281809f05",
            "observedAt": "2026-12-09T13:30:00Z"
        }
    ]
}
```

One reading, of 13:30, which the first cycle wrote. The temporal representation holds the attributes that have an `observedAt`, here `LAeq` alone. The station's next reading, of 13:40, was stored by the broker at 13:42:03, the second the second cycle started, and a cycle reads what was modified before the second it starts, so that reading waits for the third cycle. The stations report five to ten minutes apart and the cycles run every five, so after two cycles a station holds one reading or two. Five held two, among them Candido dos Reis:

```bash
curl "http://localhost:1056/ngsi-ld/v1/temporal/entities/urn:ngsi-ld:NoiseLevelObserved:porto:noise:ubiwhere:5a8af0280de8eb4bab42510c" \
    -H 'Link: <https://raw.githubusercontent.com/smart-data-models/dataModel.Environment/master/context.jsonld>; rel="http://www.w3.org/ns/json-ld#context"; type="application/ld+json"'
```

```json
{
    "id": "urn:ngsi-ld:NoiseLevelObserved:porto:noise:ubiwhere:5a8af0280de8eb4bab42510c",
    "type": "NoiseLevelObserved",
    "LAeq": [
        {
            "type": "Property",
            "value": 63.3,
            "instanceId": "urn:ngsi-ld:attribute:instance:01a25b05-8e64-7779-853b-9f1d2f17a1e8",
            "observedAt": "2026-12-09T13:30:00Z"
        },
        {
            "type": "Property",
            "value": 64.8,
            "instanceId": "urn:ngsi-ld:attribute:instance:01a25b0a-3420-72f2-8dfa-1d829d6248e5",
            "observedAt": "2026-12-09T13:40:00Z"
        }
    ]
}
```

Each instance has an `instanceId` of its own (clause 4.5.7), and each sits at the end of its five minutes, not at the minute the broker stored it. The station's other attributes, `name`, `location`, `dateObservedFrom` and `dateObservedTo`, describe the station and the period, and Andromeda keeps them in its current state, which the entities endpoint returns:

```bash
curl "http://localhost:1056/ngsi-ld/v1/entities/urn:ngsi-ld:NoiseLevelObserved:porto:noise:ubiwhere:5b86727f0dde591949ba500b" \
    -H 'Link: <https://raw.githubusercontent.com/smart-data-models/dataModel.Environment/master/context.jsonld>; rel="http://www.w3.org/ns/json-ld#context"; type="application/ld+json"'
```

```json
{
    "id": "urn:ngsi-ld:NoiseLevelObserved:porto:noise:ubiwhere:5b86727f0dde591949ba500b",
    "type": "NoiseLevelObserved",
    "LAeq": {
        "type": "Property",
        "value": 68.9,
        "observedAt": "2026-12-09T13:30:00Z"
    },
    "dateObservedFrom": {
        "type": "Property",
        "value": "2026-12-09T13:25:00Z",
        "valueType": "DateTime"
    },
    "dateObservedTo": {
        "type": "Property",
        "value": "2026-12-09T13:30:00Z",
        "valueType": "DateTime"
    },
    "name": {
        "type": "Property",
        "value": "Asprela Polo Universitario"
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

`LAeq` there is the latest instance of its series. The same query by type, `?type=NoiseLevelObserved&count=true`, counted 9 in the `NGSILD-Results-Count` header: every station the cycles wrote.

The history starts at the first cycle, and outlives the source: a station the city removes from its broker is in no later answer, and keeps every reading it had at the destination, since Cassiopeia removes nothing and the temporal API keeps every instance. A reset makes the next cycle read every station of the last hour again, and the temporal API then stores those readings a second time. [Example 53](../53-ngsi-v2-broker-mirror/example.md#start-again) covers the cursor: where it starts, how to show it, and how to reset it.

When you are done, stop the broker and discard its data, and reset the cursor if you want the next run to start over:

```bash
docker compose down -v
cassiopeia ngsi-v2 cursor reset porto-noise-history
```
