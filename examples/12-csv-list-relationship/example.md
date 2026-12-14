# Mapping CSV lists with a ListRelationship

This example changes one attribute in the [five-source graph](../11-csv-relationship-graph/example.md). The earlier route mapping kept only the first aircraft code because the Flight Smart Data Model defines `hasAircraftModel` as a single relationship. Routes often list several aircraft, so this version uses a `ListRelationship` and keeps every code. That matches the source better, but it no longer matches the published Flight schema.

## Get the data

The five [OpenFlights](https://github.com/jpatokal/openflights) files are the same ones [example 11](../11-csv-relationship-graph/example.md) reads, under the Open Database License (ODbL). Download them into this example's `data` directory:

```bash
mkdir -p data
curl --fail --location --output data/countries.dat https://raw.githubusercontent.com/jpatokal/openflights/master/data/countries.dat
curl --fail --location --output data/planes.dat https://raw.githubusercontent.com/jpatokal/openflights/master/data/planes.dat
curl --fail --location --output data/airports.dat https://raw.githubusercontent.com/jpatokal/openflights/master/data/airports.dat
curl --fail --location --output data/airlines.dat https://raw.githubusercontent.com/jpatokal/openflights/master/data/airlines.dat
curl --fail --location --output data/routes.dat https://raw.githubusercontent.com/jpatokal/openflights/master/data/routes.dat
cassiopeia sdm download
```

The country and aircraft lists repeat some entities, as the [one row per entity](../11-csv-relationship-graph/example.md#one-row-per-entity) section of example 11 explains. Collapse them to one row per entity with the three awk scripts in this directory, [openflights-csv.awk](openflights-csv.awk), [collapse-countries.awk](collapse-countries.awk), and [collapse-planes.awk](collapse-planes.awk):

```bash
awk -f openflights-csv.awk -f collapse-countries.awk data/countries.dat > data/countries.csv
awk -f openflights-csv.awk -f collapse-planes.awk data/planes.dat > data/aircraft-models.csv
```

## What changes

Only the route mapping's aircraft attribute changes. The country, aircraft-model, airport, and airline mappings, along with the other three route relationships, are unchanged.

In example 11 the attribute was a single relationship to the first code:

```json5
hasAircraftModel: {
    type: "Relationship",
    object: "{% if this[8] %}urn:ngsi-ld:AircraftModel:{{ this[8] | tokens | first }}{% endif %}",
    objectType: "AircraftModel",
},
```

Here it is a `ListRelationship` over the whole equipment field:

```json5
hasAircraftModel: {
    type: "ListRelationship",
    objectList: {
        each: "{{ this[8] | tokens }}",
        object: "urn:ngsi-ld:AircraftModel:{{ item }}",
    },
    objectType: "AircraftModel",
},
```

## A relationship with many objects

A `Relationship` points to one entity through `object`. A `ListRelationship` points to several through `objectList`. It is the NGSI-LD type for a one-to-many link held in one attribute (ETSI GS CIM 009 v1.9.1 clause 4.5.22). A route using three aircraft types therefore has three objects in `hasAircraftModel`.

In the `each` form of `objectList`, `each` names the list of items and `object` is a URI template rendered once per item, with the item available as `{{ item }}`. The [`tokens`](https://vela-tools.github.io/cassiopeia/docs/guides/templates#tokens) filter builds the list: it splits the equipment field on whitespace and commas, so `"744 777"` becomes links to `AircraftModel:744` and `AircraftModel:777`. A lone text code such as `CR2`, or a numeric code such as `320`, which the CSV reader has already read as a number, produces a one-object list. A route with no equipment gives no items, so the relationship is left out and the Flight is still written.

## The catch: it is off-spec

The Flight model predates `ListRelationship`. Its schema describes `hasAircraftModel` as an array of relationship instances, not as an `objectList`, so this output does not conform. Strict validation fails with:

```text
× Entity urn:ngsi-ld:Flight:2B-AER-KZN of type 'Flight' does not conform to its schema: 1 violation(s), first at '/hasAircraftModel': ["urn:ngsi-ld:AircraftModel:CR2"] is not valid under any of the schemas listed in the 'anyOf' keyword
```

That mismatch is intentional. `ListRelationship` describes the route more accurately than the published schema does. The manifest sets `validation.mode` to `"warn"`, so Cassiopeia writes every Flight and counts the mismatch as one warning per entity, reported once for the type:

```text
! 67645 'Flight' entities do not conform to their schema (first: urn:ngsi-ld:Flight:2B-AER-KZN)
```

The 18 Flights left out of that count have no `hasAircraftModel` at all, because their equipment field is blank or `\N`. The other three schema-backed types, `Airport`, `Airline`, and `AircraftModel`, still pass, while `Country` has no schema, which `warn` mode lets through without a word.

```json5
output: {
    target: "file",
    directory: "out",
    context: "none",
    validation: {
        mode: "warn",
    },
},
```

## Run it

The datasets and download commands are the same as the [previous example](../11-csv-relationship-graph/example.md).

```bash
cassiopeia map \
    --manifest manifest.json5
```

The same run in a container mounts this directory at `/data` and makes it the working directory, so the paths do not change. For Podman, replace `docker` with `podman` and drop the `--user` line: rootless Podman already maps the container's root to your user.

```bash
docker run --rm \
    --user "$(id -u):$(id -g)" \
    --volume "$PWD:/data" \
    --volume "$HOME/.cache/cassiopeia-examples/schemas:/var/lib/cassiopeia/schemas" \
    --workdir /data \
    ghcr.io/vela-tools/cassiopeia:v1.3.1 \
    map \
    --manifest manifest.json5
```

From the repository root, the runner downloads the dataset, runs the mapping, and checks the output in one step:

```bash
cargo run -- run 12
cargo run -- run 12 --runtime docker
```

## Read the result

A route flown with three aircraft types now carries all three links in one attribute:

```json
{
    "id": "urn:ngsi-ld:Flight:JJ-GRU-SCL",
    "type": "Flight",
    "belongsToAirline": {
        "type": "Relationship",
        "object": "urn:ngsi-ld:Airline:4867",
        "objectType": "Airline"
    },
    "departsFromAirport": {
        "type": "Relationship",
        "object": "urn:ngsi-ld:Airport:2564",
        "objectType": "Airport"
    },
    "arrivesToAirport": {
        "type": "Relationship",
        "object": "urn:ngsi-ld:Airport:2650",
        "objectType": "Airport"
    },
    "hasAircraftModel": {
        "type": "ListRelationship",
        "objectList": [
            { "object": "urn:ngsi-ld:AircraftModel:773" },
            { "object": "urn:ngsi-ld:AircraftModel:320" },
            { "object": "urn:ngsi-ld:AircraftModel:330" }
        ],
        "objectType": "AircraftModel"
    }
}
```

The airline, departure, and arrival relationships are unchanged. Only the aircraft link has changed from one object to a list.

## Which to reach for

The [SDM-compliant version](../11-csv-relationship-graph/example.md) is the interoperable default. This version gives up that conformance to preserve all aircraft in the source, which is useful when the consumer understands `ListRelationship`. Both outputs use the same data; only the attribute's `type` changes.
