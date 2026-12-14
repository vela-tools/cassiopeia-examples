# Writing the relationship between two entity types of an NGSI-v2 broker

Every mapping of examples 52 to 55 writes Properties. An NGSI-v2 broker relates one entity to another with an attribute of type `Relationship`, whose value is the other entity's id as the broker serves it. In NGSI-LD the `object` of a Relationship is a URI (ETSI GS CIM 009 v1.9.1, clause 4.5.3.2), and for the relationship to resolve it must be the id that the target's own mapping writes. When that mapping wraps the target's id into the `urn:ngsi-ld:` namespace, the relationship's value has to be wrapped the same way, or the entity points at nothing. This example reads Porto's waste containers and the container models they point at, and writes both, each container with a relationship to its model that resolves.

## Get the data

The source is Porto's broker, run by Associação Porto Digital for the City of Porto at the API root `https://broker.fiware.urbanplatform.portodigital.pt/v2`, read without a key. It holds three waste containers, of the type `WasteContainer`, and three container models, of the type `WasteContainerModel`, unchanged since 2020 to 2023.

List what the broker holds:

```bash
cassiopeia ngsi-v2 types https://broker.fiware.urbanplatform.portodigital.pt/v2
```

The broker listed 18 types when this was written. These are the rows of the two this example reads:

```text
type                                 entities  attribute                  attribute types
WasteContainer                       3         category                   Array, None, StructuredValue, Text, array
WasteContainer                       3         location                   StructuredValue, geo:json
WasteContainer                       3         refWasteContainerModel     Relationship
WasteContainer                       3         serialNumber               Text
WasteContainerModel                  3         c_factor                   Number
WasteContainerModel                  3         cargoVolume                Number
WasteContainerModel                  3         depth                      Number
WasteContainerModel                  3         height                     Number
WasteContainerModel                  3         madeOf                     Text
WasteContainerModel                  3         modelName                  Text
WasteContainerModel                  3         name                       StructuredValue, Text
WasteContainerModel                  3         offset_height              Number
```

The listing is the broker's own summary, not a read of the entities: every container read for this page served `category` as a `StructuredValue` and `location` as `geo:json`. One container, as the broker serves it:

```bash
curl 'https://broker.fiware.urbanplatform.portodigital.pt/v2/entities/wastecontainer:5d9b137796c0fc75791beab4'
```

```json
{
    "id": "wastecontainer:5d9b137796c0fc75791beab4",
    "type": "WasteContainer",
    "category": { "type": "StructuredValue", "value": ["Superficie"], "metadata": {} },
    "location": {
        "type": "geo:json",
        "value": { "type": "Point", "coordinates": [-8.606768602, 41.1447101] },
        "metadata": {}
    },
    "refWasteContainerModel": {
        "type": "Relationship",
        "value": "wastecontainermodel:5d9b137796c0fc75791beab4",
        "metadata": {}
    },
    "serialNumber": { "type": "Text", "value": "-", "metadata": {} }
}
```

Its id is outside the `urn:ngsi-ld:` namespace, and so is the id of the model it points at. Its data is as a source holds data, not as a model wants it: a category in Portuguese, and `-` where the serial number is unknown.

## Get the schema

`WasteContainer` and `WasteContainerModel` are published Smart Data Models. Download the catalog once, so both validation and the models' `@context` can be resolved:

```bash
cassiopeia sdm download
```

## The relationship

The container's `refWasteContainerModel` is of the type `Relationship`, and its value is the model's id, `wastecontainermodel:5d9b137796c0fc75791beab4`. A read asks for the broker's own metadata too, and the record the mapping reads holds the attribute as served, with it:

```json
"refWasteContainerModel": {
    "type": "Relationship",
    "value": "wastecontainermodel:5d9b137796c0fc75791beab4",
    "metadata": {
        "dateCreated": { "type": "DateTime", "value": "2023-01-24T15:03:58.00Z" },
        "dateModified": { "type": "DateTime", "value": "2023-01-24T15:03:58.00Z" }
    }
}
```

The value names no type, and Porto keeps no `objectType` metadata that would. Ask the scaffold for the two types, and it says what it made of that:

```bash
cassiopeia ngsi-v2 scaffold https://broker.fiware.urbanplatform.portodigital.pt/v2 \
    --type WasteContainer \
    --type WasteContainerModel \
    --output scaffolded
```

On 9 December 2026 it printed:

```text
`WasteContainer`: `location` is written as `location_`: it is no location, while NGSI-LD makes an attribute of that name a GeoProperty
`WasteContainer`: `location` is served as `geo:json` and `StructuredValue`, types of several kinds; it is written as a Property
`WasteContainer`: `refWasteContainerModel` is taken to point at `WasteContainerModel`, by its name; check its object and objectType
`WasteContainer`: Smart Data Models of its name, which dataModel could name: `dataModel.WasteManagement/WasteContainer`
`WasteContainerModel`: Smart Data Models of its name, which dataModel could name: `dataModel.WasteManagement/WasteContainerModel`
```

The third note is the relationship's. With no `objectType`, the scaffold takes the target type from the attribute's name, by the convention that a relationship to a `WasteContainerModel` is called `refWasteContainerModel`, and only because the broker holds a type of that name. It then writes a Relationship to that type, and asks a person to check the guess:

```json5
refWasteContainerModel: { type: "Relationship", object: "{% if attributes.refWasteContainerModel.value %}{% if attributes.refWasteContainerModel.value is starting_with(pat='urn:ngsi-ld:') %}{{ attributes.refWasteContainerModel.value | safe }}{% else %}urn:ngsi-ld:WasteContainerModel:{{ attributes.refWasteContainerModel.value }}{% endif %}{% endif %}", objectType: "WasteContainerModel" },
```

The check is the one this page makes: each container's value is the id of a model the broker holds, and each container points at a model of its own. The guess is right, and the mapping below keeps the scaffold's relationship. Without a type of that name the scaffold would not guess: it would write the attribute as a Property holding the value as served, which loses nothing, where a Relationship to an id built from a wrong type would point at nothing without any warning. The other notes are example 54's, which [its page](../54-ngsi-v2-scaffolded-mappings/example.md#the-notes) goes through.

## The mappings

Each type has a mapping of its own, written by hand. [waste-container-model.json5](waste-container-model.json5) writes the model's id:

```json5
id: "{% if entity.id is starting_with(pat='urn:ngsi-ld:') %}{{ entity.id | safe }}{% else %}urn:ngsi-ld:WasteContainerModel:{{ entity.id }}{% endif %}",
dataModel: "dataModel.WasteManagement/WasteContainerModel",
```

[waste-container.json5](waste-container.json5) writes the container's id the same way, and the relationship to the model:

```json5
id: "{% if entity.id is starting_with(pat='urn:ngsi-ld:') %}{{ entity.id | safe }}{% else %}urn:ngsi-ld:WasteContainer:{{ entity.id }}{% endif %}",
dataModel: "dataModel.WasteManagement/WasteContainer",
refWasteContainerModel: {
    type: "Relationship",
    object: "{% if attributes.refWasteContainerModel.value %}{% if attributes.refWasteContainerModel.value is starting_with(pat='urn:ngsi-ld:') %}{{ attributes.refWasteContainerModel.value | safe }}{% else %}urn:ngsi-ld:WasteContainerModel:{{ attributes.refWasteContainerModel.value }}{% endif %}{% endif %}",
    objectType: "WasteContainerModel",
},
```

The model's id `wastecontainermodel:5d9b137796c0fc75791beab4` is outside the namespace, so its template writes `urn:ngsi-ld:WasteContainerModel:wastecontainermodel:5d9b137796c0fc75791beab4`. The colon stays as it is, since a URI admits `:` in a path segment unencoded ([URI templates](https://vela-tools.github.io/cassiopeia/docs/guides/templates#uri-templates)). The container's value is that same id, and the `object` tests it and wraps it with the same text, so it gives the same URI; a value already in the namespace is kept by both. A relationship written any other way, the value as served or behind another prefix, names an entity no mapping writes. The outer test leaves the relationship out of a container without the attribute, where printing the missing value would fail the template. `objectType` names the target's type (clause 4.5.3.2), so a consumer knows what the object is without asking for it.

The model's enumeration of categories holds `fixed`, `ground`, `other`, `portable` and `underground`, and Porto serves `["Superficie"]`, a container at street level:

```json5
category: {
    value: "{% if attributes.category.value %}{{ [ 'ground' for c in attributes.category.value if c == 'Superficie' ] }}{% endif %}",
},
```

The list comprehension writes each item `Superficie` as `ground` and leaves any other item out. It is the template's only expression, so its value stays an array ([Keep a value's type](https://vela-tools.github.io/cassiopeia/docs/guides/templates#keep-a-values-type)), and a category left with no item is an empty array, which leaves the attribute out without a warning. Written as served, `["Superficie"]` would fail the model's schema, and under `fail-when-schema` stop the run.

Porto serves `-` where a value is unknown, which is no serial number and no model name, and a volume of `0` on every model, a container that would hold nothing. The mappings leave all three out:

```json5
serialNumber: {
    value: "{% if attributes.serialNumber.value and attributes.serialNumber.value != '-' %}{{ attributes.serialNumber.value }}{% endif %}",
},
modelName: {
    value: "{% if attributes.modelName.value and attributes.modelName.value != '-' %}{{ attributes.modelName.value }}{% endif %}",
},
cargoVolume: {
    value: "{% if attributes.cargoVolume.value and attributes.cargoVolume.value > 0 %}{{ attributes.cargoVolume.value }}{% endif %}",
},
```

Each first tests that the attribute is there, since a comparison of a value the record lacks would fail the template. `name`, `height`, `depth` and `madeOf` are written as served. `c_factor` and `offset_height` are Porto's own, no model defines them, and the mapping does not name them, so they are not written.

## Run it

```bash
cassiopeia map \
    --manifest manifest.json5
```

The [manifest](manifest.json5) reads the two types from the broker, routes each to its mapping, and writes the entities as files with the `@context` of the models' repository, validated against their schemas. The same run in a container mounts this directory at `/data` and makes it the working directory, so the paths do not change. For Podman, replace `docker` with `podman` and drop the `--user` line: rootless Podman already maps the container's root to your user.

```bash
docker run --rm \
    --user "$(id -u):$(id -g)" \
    --volume "$PWD:/data" \
    --volume "$HOME/.cache/cassiopeia-examples/schemas:/var/lib/cassiopeia/schemas" \
    --workdir /data \
    ghcr.io/vela-tools/cassiopeia:v1.4.0 \
    map \
    --manifest manifest.json5
```

From the repository root, the runner runs the mapping and checks the output in one step:

```bash
cargo run -- run 56
cargo run -- run 56 --runtime docker
```

The run reads both types in about a second and writes `out/WasteContainer.jsonld` and `out/WasteContainerModel.jsonld`, three entities each, with the service path warning [example 52](../52-ngsi-v2-current-read/example.md#the-manifest) explains.

## Read the result

On 9 December 2026 the run wrote the container above as:

```json
{
    "@context": "https://raw.githubusercontent.com/smart-data-models/dataModel.WasteManagement/master/context.jsonld",
    "id": "urn:ngsi-ld:WasteContainer:wastecontainer:5d9b137796c0fc75791beab4",
    "type": "WasteContainer",
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                -8.606768602,
                41.1447101
            ]
        }
    },
    "refWasteContainerModel": {
        "type": "Relationship",
        "object": "urn:ngsi-ld:WasteContainerModel:wastecontainermodel:5d9b137796c0fc75791beab4",
        "objectType": "WasteContainerModel"
    },
    "category": {
        "type": "Property",
        "value": [
            "ground"
        ]
    }
}
```

and the model it points at as:

```json
{
    "@context": "https://raw.githubusercontent.com/smart-data-models/dataModel.WasteManagement/master/context.jsonld",
    "id": "urn:ngsi-ld:WasteContainerModel:wastecontainermodel:5d9b137796c0fc75791beab4",
    "type": "WasteContainerModel",
    "name": {
        "type": "Property",
        "value": "wastecontainermodel:Rua_de_Alexandre_Herculano_Com_Praça_Batalha"
    },
    "height": {
        "type": "Property",
        "value": 1.13
    },
    "depth": {
        "type": "Property",
        "value": 0.83
    },
    "madeOf": {
        "type": "Property",
        "value": "other"
    }
}
```

The container's `refWasteContainerModel.object` is the model's `id`, character for character, and so is every other container's: the relationship resolves. The container has no `serialNumber` and the model no `modelName` or `cargoVolume`, since Porto knows none of them, and the model's `name` is a street's, as Porto writes it.

Porto's relationships name one entity each. A relationship whose value is a list of ids is written as a Relationship with one object per item, or as a ListRelationship where the order of the list matters, and [Mapping an NGSI-v2 record](https://vela-tools.github.io/cassiopeia/docs/guides/source-formats#mapping-an-ngsi-v2-record) gives the rule for each kind of value.
