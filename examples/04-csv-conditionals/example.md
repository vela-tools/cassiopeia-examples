# Using CSV conditionals for nested attributes

Here, a semicolon-delimited bike-sharing CSV from Milan becomes `BikeHireDockingStation` entities. Tera conditionals translate source codes, an object in `value` builds the address, and Cassiopeia checks the result against the published Smart Data Model before writing it.

## Get the data

The dataset is the [BikeMi docking station locations](https://dati.comune.milano.it/dataset/ds65_infogeo_aree_sosta_bike_sharing_localizzazione_), published by the Comune di Milano on its open data portal under a Creative Commons Attribution licence. It has 325 stations, one per row.

Download it into this example's `data` directory:

```bash
curl --fail --location --output data/bikemi_stazioni.csv https://dati.comune.milano.it/dataset/cc065002-cd21-4dcb-b84f-bba2fd9e0c86/resource/4c31029c-22c9-49f7-b145-91374feac41c/download/bikemi_stazioni.csv
```

## Get the schemas

Validation checks each entity against the JSON Schema of its data model. Download the Smart Data Models catalog once; Cassiopeia stores it in a local folder and reuses it on every run:

```bash
cassiopeia sdm download
```

## The record shape

The file uses semicolons as delimiters and quotes its numeric fields. One row looks like this:

```text
id_amat;stato;numero;nome;tipo;stalli;sede;id_via;indirizzo;civico;zd_attuale;anno;LONG_X_4326;LAT_Y_4326;Location
"1";attiva;"001";Duomo;Monofacciale;"24";Carreggiata;"1";PIAZZA DEL DUOMO;;"1";"2008";9.18914146264194;45.4647459734151;"(45.4647459734151, 9.18914146264194)"
```

The mapping uses the station id (`id_amat`), status (`stato`), code (`numero`), name (`nome`), rack type (`tipo`), capacity (`stalli`), address fields (`indirizzo`, `civico`), and coordinates (`LONG_X_4326`, `LAT_Y_4326`). Cassiopeia detects the delimiter and quoting, so `stalli` becomes the number `24` rather than the text `"24"`.

## Derive values with conditionals

Two source fields need translating before they fit the model. A `value` can contain a Tera `{% if %}` block, which lets the mapping turn a code or free-text value into the model's expected value.

The model's `status` is an enumerated Property. It accepts values such as `working`, `outOfService`, and `full`, while the source contains Italian text such as `attiva`. A conditional maps the source value to the model's enum:

```json5
status: {
    value: "{% if stato == 'attiva' %}working{% else %}outOfService{% endif %}",
},
```

The rack type has three possible codes. `description` uses `{% elif %}` and a final `{% else %}` to turn them into readable sentences:

```json5
description: {
    value: "{% if tipo == 'Monofacciale' %}Single-sided docking rack{% elif tipo == 'Bifacciale' %}Double-sided docking rack{% else %}Virtual station{% endif %}",
},
```

## Build a nested object

An NGSI-LD Property can hold a structured object. The model's `address` is a `PostalAddress`, so the mapping writes an object in `value`, whose members are templates or literal text. Since only some rows have a house number, the conditional street address appends `civico` only when it is present. A template with tags renders text, so `streetAddress` is text whatever type `civico` has.

```json5
address: {
    value: {
        streetAddress: "{% if civico %}{{ indirizzo }} {{ civico }}{% else %}{{ indirizzo }}{% endif %}",
        addressLocality: "Milano",
        addressCountry: "IT",
    },
},
```

## Write the mapping

The full mapping is in [station.json5](station.json5). Its `dataModel`, `dataModel.Transportation/BikeHireDockingStation`, identifies the published model, lets validation find its schema, and gives the entities their type. The mapping also copies the name and provider, writes the station code as text, keeps the capacity as the number the CSV reader already found, and builds the location from the coordinate pair.

The model requires `stationCode` to be text, but a CSV reader turns a value such as `402` into a number, while `034` keeps its leading zero and stays text. `as: "string"` writes every station code as text. The other attributes need no `as`: the CSV reader has already made `stalli` a number, and the templates that render text give text.

```json5
{
    version: "v5",
    entities: {
        bikeHireDockingStation: {
            id: "urn:ngsi-ld:BikeHireDockingStation:{{ id_amat }}",
            dataModel: "dataModel.Transportation/BikeHireDockingStation",
            name: { value: "{{ nome }}" },
            // The model requires text. A number with a leading zero (`034`) stays text, but `402`
            // is read as a number, so `as` writes every station number as text.
            stationCode: { value: "{{ numero }}", as: "string" },
            status: {
                // 'stato' is Italian free text ("attiva"); the model's status is a fixed enum.
                value: "{% if stato == 'attiva' %}working{% else %}outOfService{% endif %}",
            },
            description: {
                // Turn the physical rack type into a readable sentence.
                value: "{% if tipo == 'Monofacciale' %}Single-sided docking rack{% elif tipo == 'Bifacciale' %}Double-sided docking rack{% else %}Virtual station{% endif %}",
            },
            totalSlotNumber: { value: "{{ stalli }}" },
            dataProvider: { value: "Comune di Milano" },
            location: {
                type: "GeoProperty",
                // GeoJSON coordinates are ordered longitude, then latitude.
                value: {
                    type: "Point",
                    coordinates: ["{{ LONG_X_4326 }}", "{{ LAT_Y_4326 }}"],
                },
            },
            address: {
                value: {
                    // The house number is present on only some rows; append it when it is.
                    streetAddress: "{% if civico %}{{ indirizzo }} {{ civico }}{% else %}{{ indirizzo }}{% endif %}",
                    addressLocality: "Milano",
                    addressCountry: "IT",
                },
            },
        },
    },
}
```

## Run it

Run the mapping from this directory:

```bash
cassiopeia map \
    --input data/bikemi_stazioni.csv \
    --mapping station.json5 \
    --type csv \
    --output out \
    --context none \
    --validation-mode fail \
    --validation-representation simplified
```

The same run in a container mounts this directory at `/data` and makes it the working directory, so the paths do not change. For Podman, replace `docker` with `podman` and drop the `--user` line: rootless Podman already maps the container's root to your user.

```bash
docker run --rm \
    --user "$(id -u):$(id -g)" \
    --volume "$PWD:/data" \
    --volume "$HOME/.cache/cassiopeia-examples/schemas:/var/lib/cassiopeia/schemas" \
    --workdir /data \
    ghcr.io/vela-tools/cassiopeia:v1.4.0 \
    map \
    --input data/bikemi_stazioni.csv \
    --mapping station.json5 \
    --type csv \
    --output out \
    --context none \
    --validation-mode fail \
    --validation-representation simplified
```

From the repository root, the runner downloads the dataset, runs the mapping, and checks the output in one step:

```bash
cargo run -- run 04
cargo run -- run 04 --runtime docker
```

`--validation-mode fail` stops the run if any entity fails its schema. `--validation-representation simplified` checks the key-values form described by Smart Data Model schemas, so `status` is validated as the string `"working"`, not as its normalized Property wrapper. Cassiopeia finds the schema for `dataModel.Transportation/BikeHireDockingStation` in the folder populated by `cassiopeia sdm download`.

The command creates `out/BikeHireDockingStation.json`, a single JSON array of 325 `BikeHireDockingStation` entities.

## Read the result

The default output is normalized, so each attribute carries its NGSI-LD type. Station `034`, whose row has a house number, comes out like this:

```json
{
    "id": "urn:ngsi-ld:BikeHireDockingStation:38",
    "type": "BikeHireDockingStation",
    "name": {
        "type": "Property",
        "value": "Cairoli"
    },
    "stationCode": {
        "type": "Property",
        "value": "034"
    },
    "status": {
        "type": "Property",
        "value": "working"
    },
    "description": {
        "type": "Property",
        "value": "Single-sided docking rack"
    },
    "totalSlotNumber": {
        "type": "Property",
        "value": 21
    },
    "dataProvider": {
        "type": "Property",
        "value": "Comune di Milano"
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                9.18215375148315,
                45.4676530174474
            ]
        }
    },
    "address": {
        "type": "Property",
        "value": {
            "streetAddress": "VIA SAN GIOVANNI SUL MURO 1",
            "addressLocality": "Milano",
            "addressCountry": "IT"
        }
    }
}
```

The conditionals have done their work: `status` is the enum value `working`, `description` is the sentence for a single-sided rack, and `streetAddress` carries the house number `1` because this row supplied one. Every one of these entities passed the `BikeHireDockingStation` schema.
