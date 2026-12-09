# Creating synthetic JSON entities from a field

Most examples create one entity per source record. This one also creates `Country` entities from the comma-separated country field in each mountain record, without a separate country file. Mountains link to those synthetic countries, can link to a parent mountain, and get a GeoJSON point from a sexagesimal coordinate string.

## Get the data

One file, a list of the 120 highest mountains, from [free-json-datasets](https://github.com/sharmadhiraj/free-json-datasets):

```bash
curl --fail --location --output data/mountains.json https://raw.githubusercontent.com/sharmadhiraj/free-json-datasets/master/docs/geography-environment/list_of_highest_mountains_on_earth.json
```

The file is an envelope with descriptive fields around a `data` array. Cassiopeia uses the array as its records and ignores the surrounding fields. One record looks like this:

```json
{
    "rank": "1",
    "mountain_names": "Mount Everest, Sagarmatha, Chomolungma",
    "height_rounded": "8,849 metres (29,032 ft)",
    "prominence_rounded": "8,849 metres (29,032 ft)",
    "range": "Mahalangur Himalaya",
    "coordinates": "27°59′17″N 86°55′30″E",
    "parent_mountain": "—",
    "first_ascent": "1953",
    "country_or_region": "Nepal, China"
}
```

Nothing here is directly usable as an entity ID, coordinate pair, or foreign key. The mapping has to shape each value first.

## A coordinate function

The `coordinates` field is a labelled degrees-minutes-seconds pair, `27°59′17″N 86°55′30″E`, rather than decimal longitude and latitude. The `dms_point` template function parses both axes, applies the hemisphere signs, and returns an RFC 7946 GeoJSON `Point` in longitude-latitude order (clause 3.1.1) as JSON text. A `GeoProperty` reads its `value` as a geometry, and JSON text that spells a geometry is one:

```json5
location: { type: "GeoProperty", value: "{{ dms_point(value=coordinates) }}" },
```

The function accepts typographic primes (`′`, `″`) as well as ASCII apostrophes and quotes. Minutes and seconds may be omitted, and a trailing footnote marker is ignored, so `27°42′12″N 88°08′51″E *` parses cleanly. `dms_point` is available to any mapping, alongside `geohash`.

## A relationship from a type to itself

`parent_mountain` names the massif a mountain rises from. The parent is another mountain in the same dataset, identified by name, so `Mountain` can relate to another `Mountain`:

```json5
parentMountain: {
    type: "Relationship",
    object: "{% if parent_mountain is matching(pat='[A-Za-z]') %}urn:ngsi-ld:Mountain:{{ parent_mountain | ascii_id }}{% endif %}",
    objectType: "Mountain",
},
```

Both sides use the mountain's primary name, cleaned into an identifier segment by the [`ascii_id`](https://vela-tools.github.io/cassiopeia/docs/guides/templates#identifier-segments) filter. The `id` takes the first comma-separated item from `mountain_names`, and wherever `parent_mountain` spells the parent the same way, its relationship produces the same cleaned URN. Lhotse therefore points to `urn:ngsi-ld:Mountain:MountEverest`, the ID minted for Everest. The highest summits use an em dash for no parent. The guard wraps the whole identifier, prefix included, so for them the `object` resolves to nothing and Cassiopeia omits the relationship instead of creating a placeholder.

That match holds for 109 of the 119 parents, and only because the dataset spells them consistently. The other ten point at IDs no entity carries. Four mountains name `Dhaulagiri` and two name `Annapurna`, while the parents themselves are listed as `Dhaulagiri I` and `Annapurna I`. Talung names `Kabru`, and only `Kabru North` is listed. The Crown names `Skil Brum ( K2 )`, which cleans to `SkilBrumK2` rather than the `SkilBrum` the mountain itself gets. Jengish Chokusu and Labuche Kang III name `Ismail Samani Peak` and `Labuche Himalaya`, which are not in the list at all. Cassiopeia writes each relationship as the source states it, since a relationship's target does not have to exist in the same output. Joining two fields by name is only as reliable as the spelling the two fields share.

## Synthetic entities

The two entity types meet through `country_or_region`, a comma-separated list such as `Nepal, China`. Two entity templates read it, and each reads the same mountain record:

```json5
mountain: {
    // ...
    hasCountry: { type: "ListRelationship", objectList: "{{ ids.country }}", objectType: "Country" },
},
country: {
    each: "{{ country_or_region | tokens }}",
    id: "urn:ngsi-ld:Country:{{ item }}",
    type: "Country",
    name: { value: "{{ item }}" },
},
```

The `country` template has an `each`, so it produces one entity per item of the list, and every template of it reads the current item as `{{ item }}`. The [`tokens`](https://vela-tools.github.io/cassiopeia/docs/guides/templates#tokens) filter splits the field on whitespace and commas, so `Nepal, China` gives the items `Nepal` and `China`. This works here because every country name is one word: `tokens` also splits on whitespace, so `United States` would incorrectly become two countries.

The mountain links to them without repeating the `id` template. A template reads the identifier the record gives another entity template as `{{ ids.<label> }}`, and for a template with `each` that is the list of its items' identifiers, in item order. The `hasCountry` relationship therefore holds one object per country, and each object is the identifier of an entity the same record produces, even though no country dataset exists. See [Link the entities of a record](https://vela-tools.github.io/cassiopeia/docs/guides/mapping#link-the-entities-of-a-record) and [Produce one entity per item](https://vela-tools.github.io/cassiopeia/docs/guides/mapping#produce-one-entity-per-item).

Because the country URN comes from its name, every mountain that names `Nepal` produces the entity `urn:ngsi-ld:Country:Nepal`. The many fragments for Nepal merge into one entity. The 120 mountains name eight countries, so eight `Country` entities are written.

## The manifest

```json5
{
    version: "v1",
    inputs: [
        {
            source: "data/mountains.json",
            mapping: "mountain.json5",
            format: "json",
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

`Mountain` and `Country` are custom models with no published schemas. In `fail-when-schema` mode they are written without schema checks, just like the schemaless country in the [previous graph](../11-csv-relationship-graph/example.md), and the run counts each of them once as `schema-absent`.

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
cargo run -- run 13
cargo run -- run 13 --runtime docker
```

The run writes two files from the one input: `Mountain.json` with 120 entities and `Country.json` with 8.

## Read the result

Everest is the first row. Its coordinate is now a point, its height and prominence are whole-metre values extracted from `8,849 metres (29,032 ft)`, and it lists both countries it straddles. It has no parent, so the em dash produces no relationship:

```json
{
    "id": "urn:ngsi-ld:Mountain:MountEverest",
    "type": "Mountain",
    "name": {
        "type": "Property",
        "value": "Mount Everest"
    },
    "mountainRange": {
        "type": "Property",
        "value": "Mahalangur Himalaya"
    },
    "heightMetres": {
        "type": "Property",
        "value": 8849
    },
    "prominenceMetres": {
        "type": "Property",
        "value": 8849
    },
    "firstAscentYear": {
        "type": "Property",
        "value": 1953
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                86.925,
                27.988055555555555
            ]
        }
    },
    "hasCountry": {
        "type": "ListRelationship",
        "objectList": [
            { "object": "urn:ngsi-ld:Country:Nepal" },
            { "object": "urn:ngsi-ld:Country:China" }
        ],
        "objectType": "Country"
    }
}
```

Lhotse has a parent, and it points straight back at Everest:

```json
{
    "id": "urn:ngsi-ld:Mountain:Lhotse",
    "type": "Mountain",
    "parentMountain": {
        "type": "Relationship",
        "object": "urn:ngsi-ld:Mountain:MountEverest",
        "objectType": "Mountain"
    },
    "hasCountry": {
        "type": "ListRelationship",
        "objectList": [
            { "object": "urn:ngsi-ld:Country:China" },
            { "object": "urn:ngsi-ld:Country:Nepal" }
        ],
        "objectType": "Country"
    }
}
```

And Nepal, named by no dataset, only by the mountains that stand in it, is a `Country` entity in its own right:

```json
{
    "id": "urn:ngsi-ld:Country:Nepal",
    "type": "Country",
    "name": {
        "type": "Property",
        "value": "Nepal"
    }
}
```

An unclimbed peak carries `none` instead of a year. The guard keeps only four-digit years, so those mountains have no `firstAscentYear`. A single flat file therefore produces a connected graph of mountains, parents, and the countries named by the mountains.
