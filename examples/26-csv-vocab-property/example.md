# Mapping CSV vocabulary terms with a VocabProperty

A category from a shared vocabulary is more precise than free-form text. A `VocabProperty` stores the term's IRI in `vocab`, so different systems can use the same identifier. This example maps OpenStreetMap amenities in Slovenia to a custom `UrbanMobilityPoint` model and builds the IRI from each `amenity` value.

This is the third custom-model example. The [data-model guide](https://vela-tools.github.io/cassiopeia/docs/guides/data-models) explains why a controlled vocabulary can belong in a custom model.

## What it teaches

- The `VocabProperty` type and its `vocab` IRI.
- How to distinguish a shared-vocabulary term from an opaque code (`Property`) or a link to an entity ([`Relationship`](../10-json-relationships/example.md)).
- How to read OpenStreetMap through the keyless Overpass API in CSV form, including tab delimiters and `@`-prefixed column names.

## Get the data

[Overpass](https://overpass-api.de/) is a read-only query API for OpenStreetMap data. It needs no key and can return CSV. The query resolves Slovenia's national boundary into an area, selects six urban-mobility amenity types _within that area_, and prints five columns. Using an area rather than a rectangular box keeps the query from spilling into Croatia, Austria, Italy, and Hungary. `out center;` gives ways and relations a centroid, so every result has coordinates.

```bash
QUERY='data=[out:csv(::type,::id,::lat,::lon,amenity,name)][timeout:180];area["ISO3166-1"="SI"][admin_level=2]->.si;nwr[amenity~"^(charging_station|bicycle_rental|bicycle_parking|car_sharing|fuel|taxi)$"](area.si);out center;'
for INSTANCE in "https://overpass-api.de/api/interpreter" "https://maps.mail.ru/osm/tools/overpass/api/interpreter"; do
    curl -sS --fail --retry 3 --retry-delay 10 --retry-all-errors "$INSTANCE" \
        --user-agent "cassiopeia-examples (+https://github.com/vela-tools/cassiopeia-examples)" \
        --data-urlencode "$QUERY" \
        -o data/amenities.csv \
        && grep -q '^@type' data/amenities.csv \
        && break
done
```

The `--user-agent` line matters: the main Overpass instance answers `406 Not Acceptable` to curl's default User-Agent, so the request says what it is and where it comes from. The main instance also answers `502` or `504` for minutes at a time when it is busy, so the loop then asks a second public instance, the one at `maps.mail.ru`, and keeps a file only when it starts with the CSV header, since some instances answer an error as an HTML page with status `200`. Put your own project there when you adapt the query. The result is tab-separated and contains a few thousand rows, although the count changes as the map is edited. Replace the `ISO3166-1` value with another country code to search a different country.

## The record shape

Overpass CSV uses tabs as delimiters and prefixes special columns with `@`. Cassiopeia detects the delimiter, so the file needs no reshaping:

```text
@type	@id	@lat	@lon	amenity	name
node	14074793302	46.0472699	14.4975925	charging_station	Lj - Snežniška
node	1292047961	46.0457409	14.5061968	bicycle_rental	Bicikelj - Grudnovo nabrežje
```

`amenity` comes from OpenStreetMap's fixed [`amenity` key vocabulary](https://wiki.openstreetmap.org/wiki/Key:amenity), while `name` is often empty free text. The `@type`, `@id`, `@lat`, and `@lon` headers are not valid template identifiers, so the mapping uses the `this['...']` bracket form from the [messy-headers example](../06-csv-messy-headers/example.md). `@type` can be `node`, `way`, or `relation`, and an OSM ID is unique only within one type, so the `id` combines both fields.

## The VocabProperty

A `VocabProperty` stores a vocabulary IRI (ETSI GS CIM 009 v1.9.1 clause 4.5.20). It serializes with a `vocab` member, which holds a term, a compact IRI, or an absolute IRI that the `@context` turns into one; this example writes absolute IRIs. A value that is none of these, such as text with whitespace, drops the attribute, the run warns under `extractor-vocab-unreadable`, and the entity is still written. This type suits categories, statuses, and other terms defined by a controlled vocabulary.

The difference from a plain `Property` is the identifier. A `Property` holding `"charging_station"` contains only a literal string, so differently spelled values do not automatically match. A `VocabProperty` holding `https://wiki.openstreetmap.org/wiki/Tag:amenity=charging_station` identifies the term globally. The mapping builds that IRI by inserting the source value into the term's canonical URL in `vocab`:

```json5
category: {
    type: "VocabProperty",
    vocab: "https://wiki.openstreetmap.org/wiki/Tag:amenity={{ amenity }}",
},
```

`vocab` is a URI template, so a value inserted into its literal text is percent-encoded, as in an identifier: `amenity=ice cream` would give `amenity=ice%20cream`. The six amenity values here are lowercase words and underscores, so they come out unchanged, and the value is written as the template resolves it. `fuel` yields `.../Tag:amenity=fuel`, `taxi` yields `.../Tag:amenity=taxi`, and so on. Adding `as: "iri"` would also require an absolute IRI and write it in its normal form; it is not needed for these OpenStreetMap URLs, which are already normal.

## Write the mapping

The complete mapping is in [amenity.json5](amenity.json5):

```json5
{
    version: "v5",
    entities: {
        urbanMobilityPoint: {
            // Overpass emits the element type and id in columns headed "@type" and "@id". An OSM id is unique
            // only within a type (a node and a way can carry the same id), so the identity pairs the two to
            // stay unique across the nwr query. "@" is not a valid template identifier, so both are read
            // through the this['...'] bracket form.
            id: "urn:ngsi-ld:UrbanMobilityPoint:{{ this['@type'] }}-{{ this['@id'] }}",
            type: "UrbanMobilityPoint",
            name: { value: "{{ name }}" },
            // The OSM amenity value is a controlled-vocabulary term, not free text. A VocabProperty maps
            // the term to the canonical IRI that defines it (ETSI GS CIM 009 v1.9.1 clause 4.5.20): each
            // amenity value expands to its OSM-wiki tag page. The vocab is a URI template that inserts the
            // term, and the VocabProperty stores the resulting IRI under vocab.
            category: {
                type: "VocabProperty",
                vocab: "https://wiki.openstreetmap.org/wiki/Tag:amenity={{ amenity }}",
            },
            // Overpass "out center;" gives way- and relation-mapped features a centroid, carried in the
            // @lat/@lon columns alongside the node coordinates.
            location: {
                type: "GeoProperty",
                value: {
                    type: "Point",
                    coordinates: ["{{ this['@lon'] }}", "{{ this['@lat'] }}"],
                },
            },
        },
    },
}
```

The `id` combines the OSM element type and ID, so a node and a way with the same ID remain distinct. `name` is an ordinary Property and is omitted when empty. `location` builds a point from `@lon` and `@lat`, in GeoJSON's longitude-first order. `category` is the `VocabProperty`.

## Run it

```bash
cassiopeia map \
    --input data/amenities.csv \
    --mapping amenity.json5 \
    --type csv \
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
    --input data/amenities.csv \
    --mapping amenity.json5 \
    --type csv \
    --output out \
    --context none
```

From the repository root, the runner downloads the dataset, runs the mapping, and checks the output in one step:

```bash
cargo run -- run 26
cargo run -- run 26 --runtime docker
```

The custom model needs no context or schema, so `--context none`. The run writes `out/UrbanMobilityPoint.json`, one entity per amenity. With no published schema, every entity is written without a schema check, and the run counts that once per entity as `schema-absent`.

## Read the result

A Ljubljana charging station with its category carried as an IRI:

```json
{
    "id": "urn:ngsi-ld:UrbanMobilityPoint:node-14074793302",
    "type": "UrbanMobilityPoint",
    "name": {
        "type": "Property",
        "value": "Lj - Snežniška"
    },
    "category": {
        "type": "VocabProperty",
        "vocab": "https://wiki.openstreetmap.org/wiki/Tag:amenity=charging_station"
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                14.4975925,
                46.0472699
            ]
        }
    }
}
```

`category` is a `VocabProperty`, and `vocab` is the IRI of the OSM wiki page defining `amenity=charging_station`, not the loose string `charging_station`. Each entity carries one of six such IRIs, allowing consumers to group categories by identifier rather than by string matching.

## When a VocabProperty, and when not

Use a `VocabProperty` when a value is a controlled-vocabulary term that should be identified by IRI. Use a plain `Property` for an opaque code with no shared vocabulary, and a `Relationship` when the value points to a first-class entity rather than a vocabulary term. The [attribute-type reference](https://vela-tools.github.io/cassiopeia/docs/reference/ngsi-ld/attribute-types#vocabproperty) compares the three.
