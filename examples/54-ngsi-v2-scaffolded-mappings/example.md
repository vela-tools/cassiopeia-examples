# Scaffolding mappings from an NGSI-v2 broker

[Example 52](../52-ngsi-v2-current-read/example.md) and [example 53](../53-ngsi-v2-broker-mirror/example.md) map Porto's NGSI-v2 broker with mappings written by hand. A broker of a few dozen entity types does not start there. `cassiopeia ngsi-v2 scaffold` writes a first mapping for each entity type a broker holds, from what the broker says about it, and prints a note for everything it could not decide. The mappings are a starting point, to be read before they run. This example scaffolds the mappings of three of Porto's types, goes through the notes, and runs the reviewed mappings over the broker's current state.

## Get the data

The broker is Porto's, run by Associação Porto Digital for the City of Porto at the API root `https://broker.fiware.urbanplatform.portodigital.pt/v2`, and read without a key. The city's open data portal publishes three of its entity types as datasets, each under CC0 1.0: the weather stations as [Registos de meteorologia (rede sensores da Porto Digital)](https://dadosabertos.cm-porto.pt/dataset/urban-platform-weather-observed), the air quality stations as [Registos de qualidade do ar (rede de sensores da Porto Digital)](https://dadosabertos.cm-porto.pt/dataset/urban-platform-air-quality), and the noise stations as [Registos de monitorização de ruído (rede sensores da Porto Digital)](https://dadosabertos.cm-porto.pt/dataset/urban-platform-noise-level).
## Get the schema

The scaffold reads the Smart Data Models catalog for its notes on data models, and the run validates against it. Download it once:

```bash
cassiopeia sdm download
```

## Run the scaffold

```bash
cassiopeia ngsi-v2 scaffold https://broker.fiware.urbanplatform.portodigital.pt/v2 \
    --type WeatherObserved \
    --type AirQualityObserved \
    --type NoiseLevelObserved \
    --output scaffolded \
    --percent-decode
```

The command lists the types the broker holds, as `cassiopeia ngsi-v2 types` does, then asks for up to 100 entities of each type it is given, the oldest first, and writes one mapping per type into `scaffolded/`. It never runs a mapping and never writes an entity. `--type` names the types to write; without it, the scaffold writes all 18. `--percent-decode` reads every value that was text through `percent_decode`: Porto's producers percent-encode some of their text, such as the station name `SMPC%20Porto`, and a mapping that does not decode it writes the name with `%20` in it.

The scaffold in this folder ran on 9 December 2026 at 12:49 UTC, with a development build of Cassiopeia ahead of v1.4.0, and took half a minute. A broker changes, so the same command on another day can write other mappings; run again into an empty folder a minute later, it wrote the same four files and the same notes. It ends by naming what it wrote:

```text
mappings.json5
scaffolded · NGSI-v2 mappings
```

## What it wrote

`scaffolded/` holds one mapping per type, named after the type, and `mappings.json5`, the `mappings` list of an input:

```json5
[
    { collection: "AirQualityObserved", mapping: "AirQualityObserved.json5" },
    { collection: "NoiseLevelObserved", mapping: "NoiseLevelObserved.json5" },
    { collection: "WeatherObserved", mapping: "WeatherObserved.json5" },
]
```

This is `scaffolded/NoiseLevelObserved.json5`, whole:

```json5
{
    version: "v5",
    entities: {
        NoiseLevelObserved: {
            id: "{% if entity.id is starting_with(pat='urn:ngsi-ld:') %}{{ entity.id | safe }}{% else %}urn:ngsi-ld:NoiseLevelObserved:{{ entity.id }}{% endif %}",
            type: "NoiseLevelObserved",
            scope: "{% if entity.servicePath and entity.servicePath is matching(pat='^(/[A-Za-z][A-Za-z0-9_]*)+$') %}{{ entity.servicePath }}{% endif %}",
            LAeq: { value: "{{ attributes.LAeq.value }}" },
            dateObserved: { value: "{{ attributes.dateObserved.value | percent_decode }}" },
            dateObservedFrom: { value: "{{ attributes.dateObservedFrom.value | percent_decode }}" },
            dateObservedTo: { value: "{{ attributes.dateObservedTo.value | percent_decode }}" },
            location_: { value: "{{ attributes.location.value }}" },
            name: { value: "{{ attributes.name.value | percent_decode }}" },
        },
    },
}
```

- `id` is the template of [example 52](../52-ngsi-v2-current-read/example.md#the-mapping), which keeps an id in the `urn:ngsi-ld:` namespace and wraps any other. Every id Porto serves is in the namespace, and the scaffold writes the test anyway, for every type, since an entity read later can have an id of the other kind.
- `type` is the NGSI-v2 type, which is a legal NGSI-LD name. The scaffold binds no Smart Data Model: a type's name alone does not say which model is meant, since several subjects publish models of one name.
- `scope` is guarded as in example 52, and Porto's broker, older than Orion 3.11.0, serves no service path to fill it.
- Each attribute's kind follows from its NGSI-v2 type, as the broker's type listing gives it. `LAeq` is a `Number`, so it is a Property that keeps the number. `name` is `Text`, read through `percent_decode`.
- The listing reports `dateObserved`, `dateObservedFrom` and `dateObservedTo` under a time type and others, and `location` under `geo:json` and `StructuredValue`, so the scaffold cannot tell what they are. One declaration has one kind, so each is a Property holding the value as served. A Property named `location` would not be what NGSI-LD means by the name, a GeoProperty (ETSI GS CIM 009 v1.9.1, clause 4.7.1), so it is renamed `location_`.
- No attribute has an `observedAt` or a `unitCode`: the scaffold writes them from `TimeInstant`, `timestamp` and `unitCode` metadata, and Porto's attributes carry no metadata but the broker's own.

`scaffolded/WeatherObserved.json5` writes every attribute of Porto's weather stations, 17 of them, and `expiresAt` from the broker's `dateExpires`, which Porto's transient stations carry.

## The notes

The command printed one line for each thing it could not decide, and [`scaffolded/notes.txt`](scaffolded/notes.txt) keeps them as printed:

```text
`AirQualityObserved`: `dateObserved` is served as `DateTime`, `Text` and `StructuredValue`, types of several kinds; it is written as a Property
`AirQualityObserved`: `location` is written as `location_`: it is no location, while NGSI-LD makes an attribute of that name a GeoProperty
`AirQualityObserved`: `location` is served as `geo:json` and `StructuredValue`, types of several kinds; it is written as a Property
`AirQualityObserved`: Smart Data Models of its name, which dataModel could name: `dataModel.Environment/AirQualityObserved`
`NoiseLevelObserved`: `dateObserved` is served as `DateTime`, `StructuredValue` and `Text`, types of several kinds; it is written as a Property
`NoiseLevelObserved`: `dateObservedFrom` is served as `DateTime` and `Text`, types of several kinds; it is written as a Property
`NoiseLevelObserved`: `dateObservedTo` is served as `DateTime` and `Text`, types of several kinds; it is written as a Property
`NoiseLevelObserved`: `location` is written as `location_`: it is no location, while NGSI-LD makes an attribute of that name a GeoProperty
`NoiseLevelObserved`: `location` is served as `geo:json` and `StructuredValue`, types of several kinds; it is written as a Property
`NoiseLevelObserved`: Smart Data Models of its name, which dataModel could name: `dataModel.Environment/NoiseLevelObserved`
`WeatherObserved`: `dateObserved` is served as `DateTime`, `StructuredValue` and `Text`, types of several kinds; it is written as a Property
`WeatherObserved`: `location` is written as `location_`: it is no location, while NGSI-LD makes an attribute of that name a GeoProperty
`WeatherObserved`: `location` is served as `geo:json` and `StructuredValue`, types of several kinds; it is written as a Property
`WeatherObserved`: Smart Data Models of its name, which dataModel could name: `dataModel.Weather/WeatherObserved`
```

A note is not an error. Each names a decision the scaffold leaves to a person, and the 14 come down to three.

**Which model, if any.** For each type, the downloaded catalog holds one Smart Data Model of its name, which the note names. Porto's stations are what those models describe, so each reviewed mapping binds its model with `dataModel`. The entities are then validated against the model's schema and written with its `@context`.

**What `location` is.** The type listing reports `location` under `geo:json` and `StructuredValue`. The listing is the broker's summary of the type, and every one of the 43 stations of the three types serves its location as `geo:json` today. Each model requires `location` as a GeoProperty, so the reviewed mappings write it as one, from the record's geometry. Three of those stations add a `crs` member to their GeoJSON, and are written with a plain GeoJSON geometry all the same.

**What the dates are.** The listing reports the dates under `DateTime`, `Text` and `StructuredValue`. Every station serves them as times, as `DateTime` or, on two of the air quality stations, as text that holds a time. The models require them as times, so each is read with `valueType: "DateTime"`, which reads a time from text and writes it in UTC. Without the binding, nothing would check either decision, and the run would write each location as a Property named `location_`, which no consumer reads as a place.

## After the review

`reviewed/` holds the same four files, changed only where a note asked for a decision, each change with a comment that names its note. `mappings.json5` is unchanged:

```bash
diff -ru scaffolded reviewed
```

```diff
diff -ru scaffolded/AirQualityObserved.json5 reviewed/AirQualityObserved.json5
--- scaffolded/AirQualityObserved.json5
+++ reviewed/AirQualityObserved.json5
@@ -4,10 +4,19 @@
         AirQualityObserved: {
             id: "{% if entity.id is starting_with(pat='urn:ngsi-ld:') %}{{ entity.id | safe }}{% else %}urn:ngsi-ld:AirQualityObserved:{{ entity.id }}{% endif %}",
             type: "AirQualityObserved",
+            // Note: Smart Data Models of its name, which dataModel could name. Porto's stations follow
+            // dataModel.Environment/AirQualityObserved, so they are validated against its schema and
+            // written with its @context.
+            dataModel: "dataModel.Environment/AirQualityObserved",
             scope: "{% if entity.servicePath and entity.servicePath is matching(pat='^(/[A-Za-z][A-Za-z0-9_]*)+$') %}{{ entity.servicePath }}{% endif %}",
             co: { value: "{{ attributes.co.value }}" },
-            dateObserved: { value: "{{ attributes.dateObserved.value | percent_decode }}" },
-            location_: { value: "{{ attributes.location.value }}" },
+            // Note: dateObserved is served as DateTime, Text and StructuredValue. Every station read serves
+            // a time, as DateTime or as Text, and the model requires a time, so it is read as one.
+            dateObserved: { value: "{{ attributes.dateObserved.value }}", valueType: "DateTime" },
+            // Notes: location is served as geo:json and StructuredValue, and is written as location_. Every
+            // station read serves geo:json, and the model requires location as a GeoProperty, so it is
+            // one, read from the record's geometry.
+            location: { type: "GeoProperty", value: "{{ attributes.location.geometry }}" },
             no2: { value: "{{ attributes.no2.value }}" },
             o3: { value: "{{ attributes.o3.value }}" },
             pm10: { value: "{{ attributes.pm10.value }}" },
diff -ru scaffolded/NoiseLevelObserved.json5 reviewed/NoiseLevelObserved.json5
--- scaffolded/NoiseLevelObserved.json5
+++ reviewed/NoiseLevelObserved.json5
@@ -4,12 +4,22 @@
         NoiseLevelObserved: {
             id: "{% if entity.id is starting_with(pat='urn:ngsi-ld:') %}{{ entity.id | safe }}{% else %}urn:ngsi-ld:NoiseLevelObserved:{{ entity.id }}{% endif %}",
             type: "NoiseLevelObserved",
+            // Note: Smart Data Models of its name, which dataModel could name. Porto's stations follow
+            // dataModel.Environment/NoiseLevelObserved, so they are validated against its schema and
+            // written with its @context.
+            dataModel: "dataModel.Environment/NoiseLevelObserved",
             scope: "{% if entity.servicePath and entity.servicePath is matching(pat='^(/[A-Za-z][A-Za-z0-9_]*)+$') %}{{ entity.servicePath }}{% endif %}",
             LAeq: { value: "{{ attributes.LAeq.value }}" },
-            dateObserved: { value: "{{ attributes.dateObserved.value | percent_decode }}" },
-            dateObservedFrom: { value: "{{ attributes.dateObservedFrom.value | percent_decode }}" },
-            dateObservedTo: { value: "{{ attributes.dateObservedTo.value | percent_decode }}" },
-            location_: { value: "{{ attributes.location.value }}" },
+            // Notes: dateObserved, dateObservedFrom and dateObservedTo are each served as types of several
+            // kinds. Every station read serves the three as times, as DateTime, and the model requires
+            // the two ends of the period as times, so each is read as one.
+            dateObserved: { value: "{{ attributes.dateObserved.value }}", valueType: "DateTime" },
+            dateObservedFrom: { value: "{{ attributes.dateObservedFrom.value }}", valueType: "DateTime" },
+            dateObservedTo: { value: "{{ attributes.dateObservedTo.value }}", valueType: "DateTime" },
+            // Notes: location is served as geo:json and StructuredValue, and is written as location_. Every
+            // station read serves geo:json, and the model requires location as a GeoProperty, so it is
+            // one, read from the record's geometry.
+            location: { type: "GeoProperty", value: "{{ attributes.location.geometry }}" },
             name: { value: "{{ attributes.name.value | percent_decode }}" },
         },
     },
diff -ru scaffolded/WeatherObserved.json5 reviewed/WeatherObserved.json5
--- scaffolded/WeatherObserved.json5
+++ reviewed/WeatherObserved.json5
@@ -4,11 +4,20 @@
         WeatherObserved: {
             id: "{% if entity.id is starting_with(pat='urn:ngsi-ld:') %}{{ entity.id | safe }}{% else %}urn:ngsi-ld:WeatherObserved:{{ entity.id }}{% endif %}",
             type: "WeatherObserved",
+            // Note: Smart Data Models of its name, which dataModel could name. Porto's stations follow
+            // dataModel.Weather/WeatherObserved, so they are validated against its schema and written
+            // with its @context.
+            dataModel: "dataModel.Weather/WeatherObserved",
             scope: "{% if entity.servicePath and entity.servicePath is matching(pat='^(/[A-Za-z][A-Za-z0-9_]*)+$') %}{{ entity.servicePath }}{% endif %}",
             expiresAt: "{{ entity.dateExpires }}",
             atmosphericPressure: { value: "{{ attributes.atmosphericPressure.value }}" },
-            dateObserved: { value: "{{ attributes.dateObserved.value | percent_decode }}" },
-            location_: { value: "{{ attributes.location.value }}" },
+            // Note: dateObserved is served as DateTime, StructuredValue and Text. Every station read serves
+            // a time as DateTime, and the model requires a time, so it is read as one.
+            dateObserved: { value: "{{ attributes.dateObserved.value }}", valueType: "DateTime" },
+            // Notes: location is served as geo:json and StructuredValue, and is written as location_. Every
+            // station read serves geo:json, and the model requires location as a GeoProperty, so it is
+            // one, read from the record's geometry.
+            location: { type: "GeoProperty", value: "{{ attributes.location.geometry }}" },
             name: { value: "{{ attributes.name.value | percent_decode }}" },
             precipitation: { value: "{{ attributes.precipitation.value }}" },
             relativeHumidity: { value: "{{ attributes.relativeHumidity.value }}" },
Only in scaffolded: notes.txt
```

The dates lose `percent_decode` as they gain `valueType`: a time holds nothing a producer would encode.

Held against example 52's [`weather-observed.json5`](../52-ngsi-v2-current-read/weather-observed.json5), the reviewed `WeatherObserved.json5` writes the same `id`, `scope` and `expiresAt`, and `name`, `location` and `dateObserved` the same way. It differs in the readings:

- It writes every attribute Porto's stations serve, where example 52 writes `temperature` and `atmosphericPressure` alone. Example 52 leaves `relativeHumidity` out because Heidelberg serves it as a percentage; Porto's fractions fit the model, so here it stays. `uv_index`, which repeats `uVIndexMax` under a name the model does not define, is written too: no note asks about it, since the scaffold reads the broker, not the model.
- Its readings carry no `observedAt`. Example 52 reads each reading's time from `dateObserved`, a decision about what the producer means, which no metadata states and no note asks for.
- Neither writes a `unitCode` for Porto's stations, which serve no units.

## Run it

The manifest reads the broker with the list of `reviewed/mappings.json5`, each path taken from the manifest's folder:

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
                    mapping: "reviewed/AirQualityObserved.json5",
                },
                {
                    collection: "NoiseLevelObserved",
                    mapping: "reviewed/NoiseLevelObserved.json5",
                },
                {
                    collection: "WeatherObserved",
                    mapping: "reviewed/WeatherObserved.json5",
                },
            ],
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

From the repository root, the runner runs the mapping and checks the output in one step:

```bash
cargo run -- run 54
cargo run -- run 54 --runtime docker
```

The run reads the three types in under two seconds and writes one file per type in `out/`, each entity validated against its model: when this was written, 13 in `WeatherObserved.jsonld`, 13 in `AirQualityObserved.jsonld` and 17 in `NoiseLevelObserved.jsonld`. It warns once that Porto's broker serves no service path, as [example 52](../52-ngsi-v2-current-read/example.md#the-manifest) explains.

## Read the result

On 9 December 2026 the run wrote Porto's weather station on the Asprela campus, the one the city's catalogue names, as:

```json
{
    "@context": "https://raw.githubusercontent.com/smart-data-models/dataModel.Weather/master/context.jsonld",
    "id": "urn:ngsi-ld:WeatherObserved:porto:weather:ubiwhere:5b87a6eb0dde591949bb8b5e",
    "type": "WeatherObserved",
    "atmosphericPressure": {
        "type": "Property",
        "value": 1031.3
    },
    "dateObserved": {
        "type": "Property",
        "value": "2026-12-09T12:50:00Z",
        "valueType": "DateTime"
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
    "name": {
        "type": "Property",
        "value": "Pólo Asprela"
    },
    "precipitation": {
        "type": "Property",
        "value": 0
    },
    "relativeHumidity": {
        "type": "Property",
        "value": 0.57
    },
    "solarRadiation": {
        "type": "Property",
        "value": 490
    },
    "temperature": {
        "type": "Property",
        "value": 15.9
    },
    "uVIndexMax": {
        "type": "Property",
        "value": 6
    },
    "windDirection": {
        "type": "Property",
        "value": 156
    },
    "windSpeed": {
        "type": "Property",
        "value": 1.02777786
    },
    "uv_index": {
        "type": "Property",
        "value": 6
    }
}
```

It carries `temperature` and `atmosphericPressure` as example 52's entity does, without `observedAt`, beside the station's other readings. The air quality station `urn:ngsi-ld:AirQualityObserved:porto:environment:ubiwhere:5b97a1bde521e3053085c08c` and the noise station `urn:ngsi-ld:NoiseLevelObserved:porto:noise:ubiwhere:5b86727f0dde591949ba500b` of the same campus are in the other two files. `--percent-decode` decoded the weather station Porto serves as `SMPC%20Porto` to the name `SMPC Porto`, and its `source`, served as `Weather%20Link`, to `Weather Link`.

The scaffold writes what the broker held when it ran. An attribute a producer adds later is not written until a mapping names it, since a mapping names every attribute it writes. Running the scaffold again into another folder and comparing it with `scaffolded/` shows what the broker gained since, as `diff -ru scaffolded reviewed` shows the review's own changes. [Writing mappings with the scaffold](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#writing-mappings-with-the-scaffold) gives every rule and every note.
