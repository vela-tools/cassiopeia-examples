# Mapping CSV nested relationships in movie credits

Most relationship examples stop at the target entity. A `Flight` points to an `Airport`, or a `Route` points to an `AircraftModel`, and the link ends there. This example adds sub-attributes to a relationship: a `Movie` points to its lead `Person`, and that relationship carries another link to the `Character` the actor plays.

The source is the TMDB 5000 credits dataset. Each film stores its `cast` as an array of objects with an `id`, a `character`, and a billing `order`. The CSV reader keeps that array as a string, so the mapping decodes it before reading the first member or building the full cast list.

## Relationships can have sub-attributes

NGSI-LD allows a relationship to carry its own sub-attributes. In a mapping, a key of a declaration that is neither one of its members nor a directive declares a sub-attribute, written beside the value member exactly where the normalized representation writes it (see [Add attribute metadata](https://vela-tools.github.io/cassiopeia/docs/guides/mapping#add-attribute-metadata)). A sub-attribute is declared like an attribute, so it can be a Property or another `Relationship` (ETSI GS CIM 009 v1.9.1 clauses 4.5.2.2 and 4.5.3). The same rule applies again inside the nested attribute.

`hasLeadActor` points to a `Person` and has two sub-attributes:

- `playsCharacter` is a nested `Relationship` that points to the `Character` played by the actor.
- `billingOrder` is an ordinary `Property` containing the actor's billing position.

`hasCast` uses a `ListRelationship` to point to every cast member. It also carries a `castSize` Property, which records the size of that list.

These three shapes are different. A flat `Relationship` has one target and no sub-attributes, as in the [relationship graph example](../11-csv-relationship-graph/example.md). A multi-attribute `Relationship` has several `datasetId`-tagged instances under one attribute name, as in the [multi-attribute relationship example](../29-csv-multi-attribute-relationship/example.md). A nested `Relationship` has one target whose relationship object contains another attribute, which is the pattern used here.

## Get the data

The example uses the TMDB credits CSV. Its `cast` column contains a JSON array encoded as text. Download the file:

```bash
curl --fail --location --output data/tmdb_5000_credits.csv https://raw.githubusercontent.com/andandandand/CSV-datasets/master/tmdb_5000_credits.csv
```

Each row's `cast` cell is a JSON array stored as text. That is the input shape expected by the mapping's `as_json` filter, which parses the cell before the template reads the first member or walks the list.

## Decode the cast field

The template receives `cast` as JSON text. Each member has an `id`, a `character`, and an `order`; `as_json` turns the text into a structured value that the template can index and walk.

To read the first actor's id, use this expression in the `object` of a relationship:

```json5
object: "urn:ngsi-ld:Person:{{ cast | as_json | first | get(key='id') }}"
```

`as_json | first` selects the first cast member. `get(key='id')` then reads its id, which the template inserts into the identifier. A `{% for member in cast | as_json %}` loop can walk through every member, and `{{ cast | as_json }}` alone gives the list of members.

## Add a relationship to a relationship

`hasLeadActor` reads the first cast member's id for its own `object`, and its sub-attributes sit beside it. `playsCharacter` is a complete Relationship declaration with its own `type`, `object`, and `objectType`:

```json5
hasLeadActor: {
    type: "Relationship",
    object: "urn:ngsi-ld:Person:{{ cast | as_json | first | get(key='id') }}",
    objectType: "Person",
    playsCharacter: {
        type: "Relationship",
        object: "urn:ngsi-ld:Character:{{ cast | as_json | first | get(key='character') | ascii_id }}",
        objectType: "Character",
    },
    billingOrder: {
        value: "{{ cast | as_json | first | get(key='order') }}",
    },
},
```

A character name holds spaces and punctuation, which a URI template would percent-encode, so the [`ascii_id`](https://vela-tools.github.io/cassiopeia/docs/guides/templates#identifier-segments) filter cleans it into an identifier segment, and `Jake Sully` becomes `urn:ngsi-ld:Character:JakeSully`. If a row has no character value, the nested relationship resolves to nothing and is left out, as a top-level relationship with no object would be. `billingOrder` reads the member's `order`, a JSON number, which a Property keeps as it is.

## Add a sub-attribute to a ListRelationship

`hasCast` reads every cast member and turns them into one `objectList`. Its `castSize` Property is nested under the list relationship, so it describes the list as a whole:

```json5
hasCast: {
    type: "ListRelationship",
    objectList: {
        each: "{{ cast | as_json }}",
        object: "urn:ngsi-ld:Person:{{ item.id }}",
    },
    objectType: "Person",
    castSize: {
        value: "{{ cast | as_json | group_by(attribute='id') | length }}",
    },
},
```

`each` gives the list the elements come from, here the decoded cast, and `object` is rendered once per member with that member as `item`, so `{{ item.id }}` is its id. A `ListRelationship` links each target once, in the order it first appears, so an actor credited for two roles appears once in the `objectList`. `castSize` counts the same way: `group_by` keys the cast by `id`, and the length of the result is the number of distinct members, which is the size of the list.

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
    ghcr.io/vela-tools/cassiopeia:v1.3.1 \
    map \
    --manifest manifest.json5
```

From the repository root, the runner downloads the dataset, runs the mapping, and checks the output in one step:

```bash
cargo run -- run 30
cargo run -- run 30 --runtime docker
```

The run reads 4803 films and writes them to `Movie.json`.

## Read the result

The normalized `Movie` entity for Avatar contains the nested relationship under `hasLeadActor`. It also contains the full cast under `hasCast`. The sample below shows two entries from the cast list so the structure stays readable:

```json
{
    "id": "urn:ngsi-ld:Movie:19995",
    "type": "Movie",
    "title": {
        "type": "Property",
        "value": "Avatar"
    },
    "hasLeadActor": {
        "type": "Relationship",
        "object": "urn:ngsi-ld:Person:65731",
        "objectType": "Person",
        "playsCharacter": {
            "type": "Relationship",
            "object": "urn:ngsi-ld:Character:JakeSully",
            "objectType": "Character"
        },
        "billingOrder": {
            "type": "Property",
            "value": 0
        }
    },
    "hasCast": {
        "type": "ListRelationship",
        "objectList": [
            { "object": "urn:ngsi-ld:Person:65731" },
            { "object": "urn:ngsi-ld:Person:8691" }
        ],
        "objectType": "Person",
        "castSize": {
            "type": "Property",
            "value": 83
        }
    }
}
```

`playsCharacter` is a Relationship serialized inside `hasLeadActor`, with its own `object` and `objectType`. `castSize` is a Property serialized inside `hasCast`. A nested attribute can have its own sub-attributes, so this pattern can continue to another level when the data model needs it.

## Validation

The manifest selects `fail-when-schema` and points to the hand-authored `movie.schema.json`. Validation uses the normalized representation, so the schema can inspect `type`, `object`, `objectList`, and nested attributes directly.

The schema requires every entity to have an `id` and a `type`. When `hasLeadActor` is present, it must be a Relationship with a Person target. Its `playsCharacter` and `billingOrder` sub-attributes are checked when they are present. `hasCast` is checked in the same way, including its integer `castSize` and its `objectList`, whose every element is an object holding a Person target in its single `object` member, as the normalized representation requires (ETSI GS CIM 009 v1.9.1 clause 4.5.22.2). The schema also requires the `title` value to be text, so the mapping reads it with `as: "string"`: the CSV reader reads a title such as `2012` or `300` as a number. All 4803 films pass this validation.
