# Decoding shapefile enums into entity attributes

An ESRI shapefile is a bundle. `.shp` holds geometry, `.dbf` holds attributes, `.prj` describes the coordinate system, and `.cpg` may describe the encoding. The bundle usually arrives as a `.zip`. Cassiopeia reads it directly, reprojects geometry to WGS84, and exposes records in much the same way as GeoJSON and KML. This example maps the World Port Index to `Port` entities and translates coded columns into enumerated values.

## Get the data

The World Port Index (NGA Pub 150), redistributed by [HDX](https://data.humdata.org/):

```bash
curl --fail --location --output data/world_port_index.zip "https://data.humdata.org/dataset/3f976f27-2566-4ea7-b29e-7fc6ebc90aab/resource/060abaf3-8c9f-4df4-b7e3-5335a15c6247/download/world_port_index.zip"
```

There is nothing to unzip; the zip is the input.

## The record shape

Each feature becomes a record with a `properties` object for the `.dbf` columns and a `geometry` object containing GeoJSON. The World Port Index is a point layer, and its `.prj` already declares WGS84, so the coordinates arrive in the `[longitude, latitude]` order required by an NGSI-LD `GeoProperty`. One record's columns look like this:

```text
INDEX_NO   = 61090
PORT_NAME  = SHAKOTAN
COUNTRY    = RU
HARBORTYPE = CN
HARBORSIZE = V
SHELTER    = G
TIDE_RANGE = 3.0
MED_FACIL  = Y
geometry = {
    "type": "Point",
    "coordinates": [
        146.83333333333334,
        43.86666666666667
    ]
}
```

Columns are read as `properties.<NAME>`, while the geometry passes straight through.

## The geometry, untouched

The shapefile already carries the location, so no coordinate arithmetic is needed. A `GeoProperty` reads its `value` as a geometry, so the template `{{ geometry }}` passes the formed geometry into the attribute unchanged:

```json5
location: { type: "GeoProperty", value: "{{ geometry }}" },
```

If the source used a projected coordinate system, ingest would reproject it to WGS84 first. This file is already WGS84, so its coordinates remain unchanged.

## Codes into enumerations

The index uses many short codes. The mapping turns each code into a stable, readable token with a conditional, using the technique from the [conditionals example](../04-csv-conditionals/example.md). The port's `harbourType` has nine codes:

```json5
harbourType: {
    value: "{% if properties.HARBORTYPE == 'CN' %}{% set label = 'coastalNatural' %}{% elif properties.HARBORTYPE == 'CB' %}{% set label = 'coastalBreakwater' %}{% elif properties.HARBORTYPE == 'CT' %}{% set label = 'coastalTideGate' %}{% elif properties.HARBORTYPE == 'LC' %}{% set label = 'lakeOrCanal' %}{% elif properties.HARBORTYPE == 'OR' %}{% set label = 'openRoadstead' %}{% elif properties.HARBORTYPE == 'RB' %}{% set label = 'riverBasin' %}{% elif properties.HARBORTYPE == 'RN' %}{% set label = 'riverNatural' %}{% elif properties.HARBORTYPE == 'RT' %}{% set label = 'riverTideGate' %}{% elif properties.HARBORTYPE == 'TH' %}{% set label = 'typhoonHarbour' %}{% endif %}{% if label is defined %}{{ label }}{% endif %}",
},
```

Each branch only sets `label`, and a single expression prints it behind a guard. A template whose whole output is one `{{ }}` expression behind `if` and `set` tags gives no value when the guard suppresses it ([Keep a value's type](https://vela-tools.github.io/cassiopeia/docs/guides/templates#keep-a-values-type)), so a code that matches no branch, or an empty cell, leaves the attribute off. Writing each value as literal text in its branch would not: an unmatched code would then render empty text, and empty text is a value, written as `"value": ""`.

`harbourSize` (`V`, `S`, `M`, `L`) and `shelter` (`N`, `P`, `F`, `G`, `E`) use the same approach, so an emitted enumerated value always belongs to the vocabulary:

| Attribute | Codes | Enumerated values |
| --- | --- | --- |
| `harbourType` | CN, CB, CT, LC, OR, RB, RN, RT, TH | coastalNatural, coastalBreakwater, coastalTideGate, lakeOrCanal, openRoadstead, riverBasin, riverNatural, riverTideGate, typhoonHarbour |
| `harbourSize` | V, S, M, L | verySmall, small, medium, large |
| `shelter` | N, P, F, G, E | none, poor, fair, good, excellent |

## A measured value and a flag

Two more columns complete the port. Tidal range is measured in metres, so it carries the `MTR` unit code (see the [units example](../14-xml-unit-code/example.md)). The medical-facility column holds `Y` for 2,724 ports, `N` for 90, and nothing for the other 855. The mapping writes `true` for a `Y` and nothing otherwise, so `medicalFacilities` appears only on the ports with a recorded facility, and an `N` gives no attribute rather than `false`:

```json5
tidalRange: {
    value: "{{ properties.TIDE_RANGE }}",
    unitCode: "MTR",
},
medicalFacilities: {
    value: "{% if properties.MED_FACIL == 'Y' %}true{% endif %}",
    as: "boolean",
},
```

The `.dbf` stores the tidal range as a number, so it is written as one without any `as`. The flag template renders text, so `as: "boolean"` reads that text as the boolean it spells ([Convert values](https://vela-tools.github.io/cassiopeia/docs/guides/mapping#convert-values)).

## The manifest

The zip is the input, and its format is `shapefile`. `Port` is a custom data model, the World Port Index is its own schema, matching no published one, so it is written without a schema check:

```json5
{
    version: "v1",
    inputs: [
        {
            source: "data/world_port_index.zip",
            mapping: "port.json5",
            format: "shapefile",
        },
    ],
    output: {
        target: "file",
        directory: "out",
        context: "none",
        validation: {
            mode: "fail-when-schema",
        },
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
    ghcr.io/vela-tools/cassiopeia:v1.4.0 \
    map \
    --manifest manifest.json5
```

From the repository root, the runner downloads the dataset, runs the mapping, and checks the output in one step:

```bash
cargo run -- run 15
cargo run -- run 15 --runtime docker
```

The run writes one file, `Port.json`, with 3669 entities. `Port` is a plain data model with no published schema, so every entity is written without a schema check and the run counts that once per entity as `schema-absent`.

## Read the result

A port keyed by its index, located by its shape, and described with decoded values:

```json
{
    "id": "urn:ngsi-ld:Port:61090",
    "type": "Port",
    "name": {
        "type": "Property",
        "value": "SHAKOTAN"
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                146.83333333333334,
                43.86666666666667
            ]
        }
    },
    "alpha2CountryCode": {
        "type": "Property",
        "value": "RU"
    },
    "regionNumber": {
        "type": "Property",
        "value": 61070
    },
    "harbourType": {
        "type": "Property",
        "value": "coastalNatural"
    },
    "harbourSize": {
        "type": "Property",
        "value": "verySmall"
    },
    "shelter": {
        "type": "Property",
        "value": "good"
    },
    "tidalRange": {
        "type": "Property",
        "value": 3.0,
        "unitCode": "MTR"
    },
    "medicalFacilities": {
        "type": "Property",
        "value": true
    }
}
```

Every port follows the same pattern: cryptic source codes and raw geometry become a located entity with readable attribute values.
