# Combining CSV sources with a manifest

This example reads two unrelated OpenFlights CSV files and writes two entity types. Airport rows become `Airport` entities and airline rows become `Airline` entities, each checked against its published Smart Data Model. A manifest connects each source to its mapping and stores the shared output settings. Neither file has a header row, so the mappings address columns by position.

## Get the data

Both datasets come from [OpenFlights](https://github.com/jpatokal/openflights), which publishes them under the Open Database License (ODbL). The airports file has 7698 rows, one per airport; the airlines file has 6162, one per airline.

Download both into this example's `data` directory:

```bash
curl --fail --location --output data/airports.dat https://raw.githubusercontent.com/jpatokal/openflights/master/data/airports.dat
curl --fail --location --output data/airlines.dat https://raw.githubusercontent.com/jpatokal/openflights/master/data/airlines.dat
```

## Get the schemas

Both models are published Smart Data Models, so validation checks each entity against the model's schema. Download the catalog once; Cassiopeia stores it locally and reuses it on every run:

```bash
cassiopeia sdm download
```

## The record shape

Neither file has a header row; the first row is already data. An airport row and the first airline rows look like this:

```text
1,"Goroka Airport","Goroka","Papua New Guinea","GKA","AYGA",-6.081689834590001,145.391998291,5282,10,"U","Pacific/Port_Moresby","airport","OurAirports"
```

```text
-1,"Unknown",\N,"-","N/A",\N,\N,"Y"
2,"135 Airways",\N,"","GNL","GENERAL","United States","N"
3,"1Time Airline",\N,"1T","RNX","NEXTIME","South Africa","Y"
```

The airport columns, in order, are: id, name, city, country, IATA code, ICAO code, latitude, longitude, altitude, timezone, DST, tz name, type, and source. The airline columns are: id, name, alias, IATA code, ICAO code, callsign, country, and active flag. Missing values are written as `\N`, the null token these SQL-style dumps use; Cassiopeia reads `\N` as an absent value, not as the literal text.

## Address columns by position

A mapping normally reads a source field by name, such as `{{ city }}`. A headerless file has no field names, so the mapping uses zero-based positions: `this[0]` is the first column, `this[1]` the second, and so on. Cassiopeia recognizes that the first row is data and keeps it as a record.

The airport identifier and name are the first two columns:

```json5
airport: {
    id: "urn:ngsi-ld:Airport:{{ this[0] }}",
    dataModel: "dataModel.Aeronautics/Airport",
    name: { value: "{{ this[1] }}" },
    // ...
},
```

The `id` is a URI template: the column's value is inserted into the literal text and percent-encoded, which leaves an OpenFlights id, a plain integer, unchanged. The `dataModel` names the published model, qualified by the repository that publishes it, so validation finds its schema and the entity takes the model's type, `Airport`.

## Keep only well-formed codes

The IATA and ICAO codes are optional, but present values must have a fixed shape. The schema expects three uppercase letters for `codeIATA` and four for `codeICAO`. Since the source contains blanks, `\N`, `-`, `N/A`, and real codes, each mapping uses `matching` to keep only values that fit. A value that passes the test is text, and a template whose output is one expression keeps its value's type, so the attribute needs no reading to stay a string.

```json5
codeIATA: {
    value: "{% if this[4] is string and this[4] is matching(pat='^[A-Z]{3}$') %}{{ this[4] }}{% endif %}",
},
```

The `is string` check comes first because the CSV reader may parse a numeric-looking field as a number, while `matching` expects text. If the check fails, the source produces nothing and the attribute is omitted instead of written with an invalid value.

An airline's two-character IATA code can be all digits, such as `20`, which the CSV reader reads as the number 20. The airline mapping therefore turns the value into text with `str` before matching it, so such a code is kept. The number prints back as the same digits, because a code with a leading zero, such as `04`, is never read as a number.

The same reading touches names. A plain reference such as `{{ this[1] }}` keeps the type of the cell, so the airline named `88` would be written as the number `88`, which the model's schema rejects. The airline `name` therefore declares `as: "string"`, which writes a cell that is a number as its text. No airport name, city, or country in this file is a number, so those attributes need no `as`.

## Write the mappings

Each source has its own mapping. [airport.json5](airport.json5) builds the name, two codes, location, and nested address:

```json5
{
    version: "v5",
    entities: {
        airport: {
            // Column 0 is the OpenFlights airport id, unique across the file.
            id: "urn:ngsi-ld:Airport:{{ this[0] }}",
            // The publishing repository qualifies the model, which lets validation find its schema.
            dataModel: "dataModel.Aeronautics/Airport",
            name: { value: "{{ this[1] }}" },
            // The IATA code is column 4, but only a real 3-letter code belongs here; the source is
            // blank, "\N", or a code. `is string` skips a value the CSV reader typed as a number,
            // which `is matching` (a string test) would otherwise error on, and the pattern enforces
            // the shape the model's schema requires.
            codeIATA: {
                value: "{% if this[4] is string and this[4] is matching(pat='^[A-Z]{3}$') %}{{ this[4] }}{% endif %}",
            },
            codeICAO: {
                value: "{% if this[5] is string and this[5] is matching(pat='^[A-Z]{4}$') %}{{ this[5] }}{% endif %}",
            },
            // Columns 6 and 7 are latitude and longitude; GeoJSON orders a point longitude first.
            location: {
                type: "GeoProperty",
                value: {
                    type: "Point",
                    coordinates: ["{{ this[7] }}", "{{ this[6] }}"],
                },
            },
            address: {
                value: {
                    addressLocality: "{{ this[2] }}",
                    addressCountry: "{{ this[3] }}",
                },
            },
        },
    },
}
```

[airline.json5](airline.json5) is smaller. It maps the name, two codes with their airline-specific patterns, and the callsign, which needs no guard: the CSV reader reads a blank or `\N` cell as null, and a null value leaves the attribute out:

```json5
{
    version: "v5",
    entities: {
        airline: {
            // The OpenFlights airline id in column 0 is unique across the file.
            id: "urn:ngsi-ld:Airline:{{ this[0] }}",
            dataModel: "dataModel.Aeronautics/Airline",
            // The CSV reader reads a cell such as "88" as a number, and the model requires text.
            name: { value: "{{ this[1] }}", as: "string" },
            // The source often uses "-", "N/A", or "\N" instead of a two-character IATA code.
            // The guard skips those values, while the pattern keeps only well-formed codes.
            codeIATA: {
                value: "{% set code = this[3] | str %}{% if code is matching(pat='^[A-Z0-9]{2}$') %}{{ code }}{% endif %}",
            },
            codeICAO: {
                value: "{% if this[4] is string and this[4] is matching(pat='^[A-Z]{3}$') %}{{ this[4] }}{% endif %}",
            },
            // Column 5 is a free-text radio callsign. The CSV reader reads a blank or "\N" cell as
            // null, which leaves the attribute out.
            callSign: { value: "{{ this[5] }}" },
        },
    },
}
```

Each mapping holds one entity template, labelled `airport` or `airline`. The label only names the template inside the document; it never reaches the entity. The `location` is a `GeoProperty` whose `value` is a GeoJSON point built from the two columns, and the `address` is a `Property` whose `value` is an object built member by member. A member that resolves to nothing, such as a city that is blank, is left out of the object.

## Write the manifest

A manifest describes the sources, mappings, and output for the whole run, so the command needs no inline options. The full manifest is in [manifest.json5](manifest.json5):

```json5
{
    version: "v1",
    inputs: [
        {
            source: "data/airports.dat",
            mapping: "airport.json5",
            format: "csv",
        },
        {
            source: "data/airlines.dat",
            mapping: "airline.json5",
            format: "csv",
        },
    ],
    output: {
        target: "file",
        directory: "out",
        context: "none",
        validation: {
            mode: "fail",
        },
    },
}
```

Each `inputs` entry binds one source to one mapping. The inputs use different columns, models, and output types but share the `output` block. Setting `validation.mode` to `"fail"` checks every entity against its model's schema and stops the run on the first violation. The manifest uses version `v1`; mapping documents use version `v5`.

## Run it

The manifest supplies everything, so the command only names the manifest:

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
cargo run -- run 09
cargo run -- run 09 --runtime docker
```

Cassiopeia reads both sources, applies the matching mapping, validates the entities, and writes one file per type. The result is `out/Airport.json` with 7698 entities and `out/Airline.json` with 6162 entities.

## Read the result

The output is normalized, so each attribute carries its NGSI-LD type. The first airport row, Goroka Airport, has both codes, a location, and an address:

```json
{
    "id": "urn:ngsi-ld:Airport:1",
    "type": "Airport",
    "name": {
        "type": "Property",
        "value": "Goroka Airport"
    },
    "codeIATA": {
        "type": "Property",
        "value": "GKA"
    },
    "codeICAO": {
        "type": "Property",
        "value": "AYGA"
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                145.391998291,
                -6.081689834590001
            ]
        }
    },
    "address": {
        "type": "Property",
        "value": {
            "addressLocality": "Goroka",
            "addressCountry": "Papua New Guinea"
        }
    }
}
```

American Airlines, from the second source, is written to the airline file with its two codes and callsign:

```json
{
    "id": "urn:ngsi-ld:Airline:24",
    "type": "Airline",
    "name": {
        "type": "Property",
        "value": "American Airlines"
    },
    "codeIATA": {
        "type": "Property",
        "value": "AA"
    },
    "codeICAO": {
        "type": "Property",
        "value": "AAL"
    },
    "callSign": {
        "type": "Property",
        "value": "AMERICAN"
    }
}
```

Blank, `\N`, and malformed codes are omitted. The guards keep every emitted code within the schema's required shape, so all 13,860 entities pass validation.
