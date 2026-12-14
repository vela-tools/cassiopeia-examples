# Mapping JSON fields into entities

A JSON array of chemical elements becomes NGSI-LD `ChemicalElement` entities. Because each symbol is unique, it can serve as the entity ID. Every attribute is copied from a field, and each keeps the JSON type its source value has, so the atomic number stays a number. The [next example](../02-json-id-collision/example.md) shows what happens when the obvious identity is not unique.

## Get the data

The dataset is the periodic table data from [andrejewski/periodic-table](https://github.com/andrejewski/periodic-table), one record per chemical element. It has 118 records and is licensed under the ISC license.

Download it into this example's `data` directory:

```bash
mkdir -p data
curl --fail --location \
    --output data/element.json \
    https://raw.githubusercontent.com/andrejewski/periodic-table/master/data.json
```

The dataset is not stored in this repository, and `data` is ignored by git. The runner downloads it from the same URL, which [example.toml](example.toml) records along with the publisher and the licence.

## The record shape

The generic JSON ingestor expects a top-level array of objects. It treats each object as one record. A record from this file looks like this:

```json
{
    "atomicNumber": 1,
    "symbol": "H",
    "name": "Hydrogen",
    "standardState": "gas",
    "groupBlock": "nonmetal"
}
```

The source contains more fields than the example uses. A mapping reads the fields it names and ignores the rest. Here those fields are the atomic number, symbol, name, standard state at room temperature, and periodic-table block.

## Choose the entity identity

Every record needs an ID that remains stable when the same element appears again. That choice controls which records Cassiopeia treats as one entity. Here it is straightforward: the chemical symbol is unique across the table.

```json5
id: "urn:ngsi-ld:ChemicalElement:{{ symbol }}",
```

The `id` is a URI template: literal text with `{{ symbol }}` standing where the record's value goes. For the first record it produces `urn:ngsi-ld:ChemicalElement:H`. Cassiopeia percent-encodes every value it inserts into literal text, so a value can never add a path segment, a query, or a fragment to the identifier (ETSI GS CIM 009 v1.9.1 clause 4.5.1). Symbols are plain letters, so they pass through unchanged. See [Choose the entity identity](https://vela-tools.github.io/cassiopeia/docs/guides/mapping#choose-the-entity-identity) and [URI templates](https://vela-tools.github.io/cassiopeia/docs/guides/templates#uri-templates) for the rules.

Since symbols do not repeat, every input record gets its own entity. If a dataset has no unique field ready to use, the identity must be assembled from several fields. That is where collisions can start, as the [next example](../02-json-id-collision/example.md) shows.

## Write the mapping

Open [element.json5](element.json5) for the full mapping:

```json5
{
    version: "v5",
    entities: {
        chemicalElement: {
            // The symbol is unique in this dataset, so it is enough to identify the entity.
            id: "urn:ngsi-ld:ChemicalElement:{{ symbol }}",
            type: "ChemicalElement",
            name: { value: "{{ name }}" },
            // The source holds a JSON number, and a plain reference keeps its type, so this needs no `as`.
            atomicNumber: { value: "{{ atomicNumber }}" },
            group: { value: "{{ groupBlock }}" },
            standardState: { value: "{{ standardState }}" },
        },
    },
}
```

A mapping declares `version: "v5"` and an `entities` object. Each entry of `entities` is an entity template, written the way the entity looks. The key, `chemicalElement` here, only names the template inside the file and is never written to the output. Cassiopeia applies every template to every record, so this mapping produces one entity per element.

The template starts with `id`, the identifier described above, and `type`, the entity's type: `ChemicalElement`. A type that belongs to a published Smart Data Model is named with `dataModel` instead, as the [GeoJSON example](../03-geojson-smart-data-model/example.md) shows. Every other key is an attribute. The key is the attribute name, and the object is its declaration. `value` holds a template that reads a field of the record, and an attribute without a `type` of its own is a `Property`. `name` and `standardState` copy the field of the same name. `group` shows that source and attribute names do not have to match: it reads `groupBlock` and writes `group`. See [Map an attribute](https://vela-tools.github.io/cassiopeia/docs/guides/mapping#map-an-attribute) for the other attribute types.

A template that holds nothing but a field reference keeps the JSON type of the value. `atomicNumber` is a number in the source, so the attribute holds the number `1`, not the text `"1"`, and the mapping has nothing to convert. Add `as` when the source value is not yet what the attribute should hold. `as: "number"` reads text such as `"21.5"` as a number, and `as: "string"` writes a number as text. The [CSV example with messy headers](../06-csv-messy-headers/example.md) uses `as: "number"` for a file whose decimals use a comma. [Convert values](https://vela-tools.github.io/cassiopeia/docs/guides/mapping#convert-values) lists every reading.

## Run it

The mapping runs the same way whether Cassiopeia is installed on the host or pulled as a container image. Both produce the same `out/ChemicalElement.json`.

### With an installed binary

Run it from this directory:

```bash
cassiopeia map \
    --input data/element.json \
    --mapping element.json5 \
    --type json \
    --output out \
    --context none
```

### With Docker or Podman

The image's entrypoint is the `cassiopeia` binary, so everything after the image name is the command above, unchanged. Mount this example directory at `/data` and make it the working directory; the relative paths then mean the same thing inside the container as they do outside it:

```bash
docker run --rm \
    --user "$(id -u):$(id -g)" \
    --volume "$PWD:/data" \
    --workdir /data \
    ghcr.io/vela-tools/cassiopeia:v1.4.0 \
    map \
    --input data/element.json \
    --mapping element.json5 \
    --type json \
    --output out \
    --context none
```

For Podman, replace `docker` with `podman` and drop the `--user` line: rootless Podman already maps the container's root to your user, and forcing a user identity there writes files nobody on the host owns. Docker needs the line, otherwise `out/` comes back owned by `root`.

This example validates nothing against a published Smart Data Model, so the container needs no schema volume. Examples that do mount one, as [Running an example](https://github.com/vela-tools/cassiopeia-examples/blob/main/docs/running-an-example.md) explains.

### In one step

From the repository root, the runner downloads the dataset, runs the mapping, and checks the output, either way:

```bash
cargo run -- run 01
cargo run -- run 01 --runtime docker
```

### What the run writes

The command uses `--context none` so the example does not need a JSON-LD context or a Smart Data Models catalog. [Output](https://vela-tools.github.io/cassiopeia/docs/guides/output) explains how to attach a real context later.

Cassiopeia writes one file per entity type. This run therefore creates `out/ChemicalElement.json`, a single JSON array of 118 `ChemicalElement` entities. `ChemicalElement` is a plain data model with no published schema, so every entity is written without a schema check and the run counts that once per entity as `schema-absent`.

## Read the result

The default representation is normalized, so each attribute includes its NGSI-LD type. Entity resolution does not preserve input order. Two output entities look like this:

```json
[
    {
        "id": "urn:ngsi-ld:ChemicalElement:H",
        "type": "ChemicalElement",
        "name": {
            "type": "Property",
            "value": "Hydrogen"
        },
        "atomicNumber": {
            "type": "Property",
            "value": 1
        },
        "group": {
            "type": "Property",
            "value": "nonmetal"
        },
        "standardState": {
            "type": "Property",
            "value": "gas"
        }
    },
    {
        "id": "urn:ngsi-ld:ChemicalElement:He",
        "type": "ChemicalElement",
        "name": {
            "type": "Property",
            "value": "Helium"
        },
        "atomicNumber": {
            "type": "Property",
            "value": 2
        },
        "group": {
            "type": "Property",
            "value": "noble gas"
        },
        "standardState": {
            "type": "Property",
            "value": "gas"
        }
    }
]
```
