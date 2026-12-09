# Scheduling repeated JSON feed mappings

Earlier examples run once and stop. A live feed needs a run that repeats as new readings arrive. This example uses a manifest to fetch an air-quality feed, map it to `AirQualityObserved`, upsert the sensor entities, and follow a `schedule`. It also shows what happens when a poll fails.

## Get the data

The [Sensor.Community](https://sensor.community/) network (formerly Luftdaten) publishes readings from thousands of citizen-run air-quality sensors without requiring a key. Its `/filter/area` endpoint returns a JSON array of readings from the last five minutes within a radius. This request covers 12 km around central Ljubljana:

```bash
curl -sS --fail --retry 3 --retry-delay 5 --retry-all-errors "https://data.sensor.community/airrohr/v1/filter/area=46.05,14.51,12" -o area.json
```

Fetch it once to inspect the shape. The manifest fetches the URL on every poll. Because the feed only covers the last five minutes, a five-minute schedule picks up readings that were not present in the previous window.

## Get the schema

`AirQualityObserved` is a published Smart Data Model. Download the catalog once, so both validation and the model's `@context` can be resolved:

```bash
cassiopeia sdm download
```

## The record shape

Each array element is one reading from one sensor. A particulate sensor such as the Nova Fitness SDS011 reports two values identified by `value_type`: `P1` is PM10 and `P2` is PM2.5.

```json
{
    "timestamp": "2026-08-25 11:56:33",
    "location": {
        "longitude": "14.474",
        "latitude": "46.072",
        "altitude": "306.1",
        "country": "SI",
        "id": 30315
    },
    "id": 30475884371,
    "sensordatavalues": [
        {
            "value_type": "P1",
            "value": "30.57"
        },
        {
            "value_type": "P2",
            "value": "13.13"
        }
    ],
    "sensor": {
        "sensor_type": {
            "name": "SDS011"
        },
        "id": 44606
    }
}
```

The mapping depends on three details. Coordinates are under `location`. Measurements are an array of `{ value_type, value }` pairs, so the mapping finds a reading by code. The record has two IDs: the top-level `id` changes on every fetch, while `sensor.id` identifies the physical sensor.

## One entity per sensor

The entity's `id` is built from `sensor.id`, not from the record's `id`:

```json5
id: "urn:ngsi-ld:AirQualityObserved:{{ sensor.id }}",
dataModel: "dataModel.Environment/AirQualityObserved",
```

The measurement `id` changes every five minutes. Building the identifier from it would create a new entity on every poll. Building it from `sensor.id` makes each poll update the same `urn:ngsi-ld:AirQualityObserved:<sensor.id>`. `dataModel` names the published Smart Data Model, and Cassiopeia reads the entity type, `AirQualityObserved`, from it. A station can have several sensors: the SDS011 above shares location `30315` with DHT22 sensor `44607`, but each sensor gets its own entity.

## Picking a reading out of the array

A measurement is not stored at a fixed key. The mapping must find the `sensordatavalues` entry with the requested `value_type`, using a template loop:

```json5
pm10: {
    value: "{% for v in sensordatavalues %}{% if v.value_type == 'P1' %}{{ v.value }}{% endif %}{% endfor %}",
    as: "number",
    observedAt: "{{ timestamp }}",
    unitCode: "GQ",
},
```

The loop emits the value whose code matches, as text, and `as: "number"` reads that text as a number. If a sensor does not report that code, the loop emits nothing, `as: "number"` receives blank text, and the attribute is left out. One mapping can therefore serve both sensor types; each entity contains only the readings its sensor provides. `unitCode` and `observedAt` sit beside the value, where the normalized representation writes them.

## Units, humidity, and the timestamp

`GQ` is the UN/CEFACT Common Code for microgram per cubic metre, and `CEL` is the code for degrees Celsius. Humidity needs one conversion: `AirQualityObserved` expects `relativeHumidity` as a ratio in `[0, 1]`, while the feed reports a percentage. The mapping divides it by 100 with `{{ v.value | float / 100 }}` and assigns `C62`, the code for "one".

The feed timestamp is `2026-08-25 11:56:33` in UTC. A space-separated stamp that names no zone is read as UTC (see [Read dates and times](https://vela-tools.github.io/cassiopeia/docs/guides/mapping#read-dates-and-times)), so `value: "{{ timestamp }}"` with `valueType: "DateTime"` writes the RFC 3339 value `2026-08-25T11:56:33Z` to `dateObserved`, and `observedAt: "{{ timestamp }}"` writes the same instant to each reading. That qualifier lets a broker retain successive polls as history. The [weather example](../14-xml-unit-code/example.md) covers units and `observedAt` in more detail.

## The manifest and the schedule

The manifest supplies the remote source, broker destination, and schedule:

```json5
{
    version: "v1",
    inputs: [
        {
            source: "https://data.sensor.community/airrohr/v1/filter/area=46.05,14.51,12",
            mapping: "air-quality.json5",
            format: "json",
        },
    ],
    onFailure: "ignore",
    output: {
        target: "context-broker",
        url: "http://localhost:9090/",
        operation: "upsert",
        context: "default",
        validation: {
            mode: "fail-when-schema",
        },
    },
    schedule: {
        mode: "every",
        value: "5m",
        jitter: "20s",
        retry: {
            maxAttempts: 3,
            backoff: "15s",
        },
    },
}
```

The `source` is an `https` URL, so Cassiopeia fetches it on every run. The output upserts to the broker at `localhost:9090`, the same Scorpio setup as in the [tropical-cyclone example](../22-csv-broker-temporal/example.md). Because `AirQualityObserved` is published, `context: "default"` resolves its `@context` from the downloaded catalog.

The `schedule` block controls the repeated runs:

- The trigger is defined by `mode` and `value`. `every` with a duration (`"5m"`, `"30s"`, `"2h"`) fires on an interval. The same fields support two alternatives: set `mode` to `cron` with a six-field expression for seconds-precision scheduling, or set it to `at` with an array of local times such as `08:00` and `20:00`.
- `jitter` adds a random delay of up to the specified duration before each run. That prevents many deployments polling the same feed from hitting it at exactly the same moment.
- `retry` repeats one failed run up to `maxAttempts` times, waiting `backoff` between attempts. It can ride out a dropped connection or a broker restart.

The top-level **`onFailure`** field, outside `schedule`, controls what happens after retries are exhausted. The default `abort` would stop a long-lived poller after the first failed request, so this manifest uses `onFailure: "ignore"`: the failure is logged, polling continues, and the command exits zero. `continue` also keeps polling but exits non-zero when a bounded schedule ends. See [Handle failures](https://vela-tools.github.io/cassiopeia/docs/guides/running#handle-failures) for the full policy.

The first run starts immediately; later runs wait for the schedule trigger. Add `repeat` to limit the number of runs or `duration` to limit its lifetime. With neither, the process runs until interrupted.

## Start the broker

The [docker-compose.yaml](docker-compose.yaml) starts [Scorpio](https://github.com/ScorpioBroker/ScorpioBroker), an open-source NGSI-LD broker backed by PostGIS. It serves the API on port 9090, the address the manifest sends to. Start it and wait for it to become healthy:

```bash
docker compose up -d
```

## Run it

```bash
cassiopeia map \
    --manifest manifest.json5
```

The same run in a container mounts this directory at `/data` and makes it the working directory, so the paths do not change. For Podman, replace `docker` with `podman` and drop the `--user` line: rootless Podman already maps the container's root to your user. `--network host` is what lets the container reach the broker: the manifest names `http://localhost:9090/`, and without it `localhost` is the container rather than the machine the broker is published on.

```bash
docker run --rm \
    --user "$(id -u):$(id -g)" \
    --network host \
    --volume "$PWD:/data" \
    --volume "$HOME/.cache/cassiopeia-examples/schemas:/var/lib/cassiopeia/schemas" \
    --workdir /data \
    ghcr.io/vela-tools/cassiopeia:v1.3.1 \
    map \
    --manifest manifest.json5
```

From the repository root, the runner downloads the dataset, runs the mapping, and checks the output in one step:

```bash
cargo run -- run 23
cargo run -- run 23 --runtime docker
```

The first poll fetches, maps, validates, and upserts immediately. The command then stays alive and logs each later poll. Stop it with Ctrl-C. To test the schedule without a broker, use `target: "file"` and a `directory`; each run will replace the output with the latest snapshot.

When you are done, stop the broker and discard its data:

```bash
docker compose down -v
```

## What you get

The station's two sensors become two entities. The SDS011 entity carries the particulate readings:

```json
{
    "id": "urn:ngsi-ld:AirQualityObserved:44606",
    "type": "AirQualityObserved",
    "dateObserved": {
        "type": "Property",
        "value": "2026-08-25T11:56:33Z",
        "valueType": "DateTime"
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                14.474,
                46.072
            ]
        }
    },
    "pm10": {
        "type": "Property",
        "value": 30.57,
        "observedAt": "2026-08-25T11:56:33Z",
        "unitCode": "GQ"
    },
    "pm25": {
        "type": "Property",
        "value": 13.13,
        "observedAt": "2026-08-25T11:56:33Z",
        "unitCode": "GQ"
    }
}
```

The DHT22 entity at the same location carries the climate readings and omits PM10 and PM2.5:

```json
{
    "id": "urn:ngsi-ld:AirQualityObserved:44607",
    "type": "AirQualityObserved",
    "dateObserved": {
        "type": "Property",
        "value": "2026-08-25T11:56:33Z",
        "valueType": "DateTime"
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                14.474,
                46.072
            ]
        }
    },
    "temperature": {
        "type": "Property",
        "value": 27.1,
        "observedAt": "2026-08-25T11:56:33Z",
        "unitCode": "CEL"
    },
    "relativeHumidity": {
        "type": "Property",
        "value": 0.618,
        "observedAt": "2026-08-25T11:56:33Z",
        "unitCode": "C62"
    }
}
```

Five minutes later, the schedule fetches the next window and upserts fresh readings onto the same sensor entities. Each update has a new `dateObserved` and `observedAt`. The broker keeps the latest value for each sensor, while the timestamps let its temporal history grow one poll at a time. [Output](https://vela-tools.github.io/cassiopeia/docs/guides/output) covers broker delivery options, and [temporal observations](../07-csv-observed-at/example.md) explains the timestamping.
