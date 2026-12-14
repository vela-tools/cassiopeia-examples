# Mapping JSON arrays with a ListProperty

Some lists are meaningful only when their order is preserved. In a day of hourly bicycle counts, each position represents one hour. NGSI-LD's `ListProperty` stores that sequence in `valueList`. This example maps a public bicycle counter to a custom `BicycleCounter` model and builds one ordered list per day.

It uses a **custom** data model because no published Smart Data Model represents an hourly counter in this shape. The [data-model guide](https://vela-tools.github.io/cassiopeia/docs/guides/data-models) explains when a custom model is appropriate.

## What it teaches

- The `ListProperty` type and its `valueList` member.
- Why preserving order matters, and why a bare value array does not make that promise to consumers.
- How preprocessing can turn a one-row-per-hour feed into one record per day with an ordered array, as in examples [21](../21-json-dataset-id/example.md) and [22](../22-csv-broker-temporal/example.md).

## Get the data

The [Fremont Bridge Bicycle Counter](https://data.seattle.gov/Transportation/Fremont-Bridge-Bicycle-Counter/65db-xm6k) is one of Seattle's oldest bike counters. The City of Seattle publishes it through its Socrata open-data portal without requiring a key. Each row represents one hour and contains a timestamp, total count, and northbound and southbound counts.

The counter reports one row per hour, but the target entity has one record per day with an ordered 24-element array. `jq` reshapes the data while fetching it, groups rows by day, and places each hourly total at its index. Nothing is stored in the repository.

```bash
curl -sS --fail --retry 3 --retry-delay 5 --retry-all-errors -G "https://data.seattle.gov/resource/65db-xm6k.json" \
    --data-urlencode "\$where=date between '2026-07-01T00:00:00' and '2026-07-07T23:59:59'" \
    --data-urlencode "\$order=date" \
    --data-urlencode "\$limit=200" \
    | jq '
      map({day: (.date[0:10]), hour: (.date[11:13] | tonumber), count: (.fremont_bridge | tonumber)})
      | group_by(.day)
      | map({
          counter: "Fremont Bridge",
          date: .[0].day,
          latitude: 47.647417,
          longitude: -122.349722,
          hourlyCounts: (reduce .[] as $r ([range(24) | 0]; .[$r.hour] = $r.count))
        })' \
    > data/counts.json
```

`[range(24) | 0]` creates a 24-element array of zeros. The `reduce` expression places each total at `hourlyCounts[hour]`, preserving the hour positions even when a row is missing. The command covers one week; change the dates for another range.

## The record shape

Each element of the reshaped array represents one counter-day. Cassiopeia's JSON ingestor turns the top-level array into one record per element, and each record becomes a `BicycleCounter`:

```json
{
    "counter": "Fremont Bridge",
    "date": "2026-07-01",
    "latitude": 47.647417,
    "longitude": -122.349722,
    "hourlyCounts": [
        35,
        17,
        12,
        9,
        21,
        39,
        142,
        312,
        456,
        343,
        232,
        185,
        166,
        189,
        221,
        347,
        648,
        589,
        301,
        325,
        217,
        134,
        92,
        58
    ]
}
```

`hourlyCounts` is already a JSON array of integers. That matters for the mapping: a bare `{{ hourlyCounts }}` reference resolves to the raw array, not to a stringified copy of it.

## The ListProperty

A `ListProperty` is an attribute whose value is an ordered list (ETSI GS CIM 009 v1.9.1 clause 4.5.21). It serializes with a `valueList` array where a `Property` would have its single `value`. Use it when values form one sequence, such as hourly readings, ranked items, or ordered route stops.

The mapping sets `type: "ListProperty"` and names the array in `valueList`, the member that holds a `ListProperty`'s values:

```json5
hourlyCounts: {
    type: "ListProperty",
    valueList: "{{ hourlyCounts }}",
},
```

The bare `{{ hourlyCounts }}` reference resolves to the actual array, so all 24 counts pass through, with their types, in the order created by preprocessing. Nothing converts them: a `ListProperty` keeps each item as it is unless `as` names a reading. That order is part of the type's meaning: a `ListProperty` tells consumers to read the values positionally.

## Write the mapping

The complete mapping is in [counter.json5](counter.json5):

```json5
{
    version: "v5",
    entities: {
        bicycleCounter: {
            // One entity per counter per day: the counter name and the day together are the identity, so
            // each day-object becomes its own BicycleCounter rather than merging into one. ascii_id keeps
            // only URN-safe characters, so the space in "Fremont Bridge" is dropped rather than %-encoded.
            id: "urn:ngsi-ld:BicycleCounter:{{ counter | ascii_id }}-{{ date }}",
            type: "BicycleCounter",
            counterName: { value: "{{ counter }}" },
            dateObserved: { value: "{{ date }}", valueType: "Date" },
            location: {
                type: "GeoProperty",
                value: {
                    type: "Point",
                    coordinates: ["{{ longitude }}", "{{ latitude }}"],
                },
            },
            // The record's hourlyCounts is already a JSON array of 24 integers, one per hour of the day.
            // A ListProperty keeps it as an ordered list (ETSI GS CIM 009 v1.9.1 clause 4.5.21): index 0
            // is the count for hour 00, index 23 the count for hour 23. {{ hourlyCounts }} is a bare field
            // reference, so it resolves to the raw array and the order the preprocessing step built is
            // preserved end to end.
            hourlyCounts: {
                type: "ListProperty",
                valueList: "{{ hourlyCounts }}",
            },
        },
    },
}
```

The `id` combines the counter name and day, so each day becomes its own entity. `Fremont Bridge-2026-07-01` becomes `urn:ngsi-ld:BicycleCounter:FremontBridge-2026-07-01`: a name holds spaces, which a URI template would percent-encode, so the [`ascii_id`](https://vela-tools.github.io/cassiopeia/docs/guides/templates#identifier-segments) filter cleans the counter name into an identifier segment of letters, digits, `-`, and `_`. `type` names the custom model, which has no published repository to name with `dataModel`. `dateObserved` reads its value as a `Date` through `valueType`, `location` builds a point from the fixed coordinates, and `hourlyCounts` is the `ListProperty`.

## Run it

A single source file, so no manifest:

```bash
cassiopeia map \
    --input data/counts.json \
    --mapping counter.json5 \
    --type json \
    --output out \
    --context none
```

The same run in a container mounts this directory at `/data` and makes it the working directory, so the paths do not change. For Podman, replace `docker` with `podman` and drop the `--user` line: rootless Podman already maps the container's root to your user.

```bash
docker run --rm \
    --user "$(id -u):$(id -g)" \
    --volume "$PWD:/data" \
    --workdir /data \
    ghcr.io/vela-tools/cassiopeia:v1.3.1 \
    map \
    --input data/counts.json \
    --mapping counter.json5 \
    --type json \
    --output out \
    --context none
```

From the repository root, the runner downloads the dataset, runs the mapping, and checks the output in one step:

```bash
cargo run -- run 24
cargo run -- run 24 --runtime docker
```

The model is a custom one, so `--context none` attaches no `@context` and there is no schema to download or validate against. The run writes `out/BicycleCounter.json`, one entity per day. Every entity is therefore written without a schema check, and the run counts that once per entity as `schema-absent`.

## Read the result

One day comes out with its twenty-four counts in order under `valueList`:

```json
{
    "id": "urn:ngsi-ld:BicycleCounter:FremontBridge-2026-07-01",
    "type": "BicycleCounter",
    "counterName": {
        "type": "Property",
        "value": "Fremont Bridge"
    },
    "dateObserved": {
        "type": "Property",
        "value": "2026-07-01",
        "valueType": "Date"
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                -122.349722,
                47.647417
            ]
        }
    },
    "hourlyCounts": {
        "type": "ListProperty",
        "valueList": [
            35,
            17,
            12,
            9,
            21,
            39,
            142,
            312,
            456,
            343,
            232,
            185,
            166,
            189,
            221,
            347,
            648,
            589,
            301,
            325,
            217,
            134,
            92,
            58
        ]
    }
}
```

The list is positional: `valueList[7]` is 312 at 07:00, `valueList[8]` is 456 at 08:00, and `valueList[16]` is 648 at 16:00. Those readings are meaningful because the order is preserved. A weekend day from the same run has a flatter pattern, with more traffic in the middle of the day, and the shared positions make the days comparable.

## When a ListProperty, and when not

Use a `ListProperty` when values form an ordered sequence read by position. Use a plain `Property` with an array when order has no meaning, and a [`ListRelationship`](../12-csv-list-relationship/example.md) when the elements link to other entities. The [attribute-type reference](https://vela-tools.github.io/cassiopeia/docs/reference/ngsi-ld/attribute-types#listproperty) compares the three.
