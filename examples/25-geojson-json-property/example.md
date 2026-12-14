# Keeping variable GeoJSON objects in a JsonProperty

Many source fields have a stable shape and can be mapped field by field. A weather alert's `parameters` object is different: its keys depend on the event type. `JsonProperty` keeps that object as JSON in `json` instead of turning each changing key into an attribute. This example maps the US National Weather Service alerts feed to a custom `WeatherAlert` model.

Like examples 24 and 26, this example uses a **custom** data model. See the [data-model guide](https://vela-tools.github.io/cassiopeia/docs/guides/data-models) for background.

## What it teaches

- The `JsonProperty` type and its `json` member.
- When a variable or opaque object should stay whole instead of becoming a set of attributes.
- How a bare reference to a nested object resolves to that object, so a `JsonProperty` can carry it through unchanged.
- How to pass a GeoJSON feature's polygon through as a `GeoProperty`, as in the [parking example](../03-geojson-smart-data-model/example.md).

## Get the data

The [National Weather Service API](https://www.weather.gov/documentation/services-web-api) publishes active watches, warnings, and advisories as a GeoJSON `FeatureCollection` without requiring an API key. It does require a non-empty `User-Agent` header. Download the current nationwide feed into this example's `data` directory:

```bash
curl -sS --fail --retry 3 --retry-delay 5 --retry-all-errors "https://api.weather.gov/alerts/active" \
    -H "User-Agent: cassiopeia-docs-example" \
    -o data/alerts.json
```

The feed is live, so its contents and size change constantly. Use a filter such as `?area=WA` for one state or `?event=Flood%20Warning` for one event type when you want a smaller sample.

That is why this example's descriptor states a floor rather than a count, and the floor it states, `at-least = 114`, sits close to the fewest alerts the nationwide feed is likely to be holding at any moment. It held 444 when this was written. Clearing the floor by a wide margin is the feed working normally; the floor is there for a quiet hour.

## The record shape

Each feature is one alert. Cassiopeia's GeoJSON ingestor exposes it as a record with `id`, `geometry`, and `properties`, accessed as `{{ id }}`, `{{ geometry }}`, and `{{ properties.<field> }}`, and with the collection's own members under `featureCollection`. This example focuses on `properties.parameters`:

```json
{
    "type": "Feature",
    "geometry": {
        "type": "Polygon",
        "coordinates": [
            [
                [
                    -100.17,
                    36.56
                ],
                [
                    -100.26,
                    36.86
                ],
                [
                    -100.0,
                    36.94
                ],
                [
                    -100.0,
                    36.61
                ],
                [
                    -100.17,
                    36.56
                ]
            ]
        ]
    },
    "properties": {
        "id": "urn:oid:2.49.0.1.840.0.85e4c31af918b2713b69d590cdf8fac54100ce41.001.1",
        "event": "Special Weather Statement",
        "severity": "Moderate",
        "certainty": "Observed",
        "urgency": "Expected",
        "headline": "Special Weather Statement issued August 26 at 2:13AM CDT by NWS Amarillo TX",
        "areaDesc": "Beaver",
        "effective": "2026-08-26T02:13:00-05:00",
        "expires": "2026-08-26T02:45:00-05:00",
        "parameters": {
            "AWIPSidentifier": [
                "SPSAMA"
            ],
            "WMOidentifier": [
                "WWUS84 KAMA 260713"
            ],
            "NWSheadline": [
                "A STRONG THUNDERSTORM WILL IMPACT SOUTHEASTERN BEAVER COUNTY THROUGH 245 AM CDT"
            ],
            "eventMotionDescription": [
                "2026-08-26T07:13:00-00:00...storm...333DEG...16KT...36.82,-100.04"
            ],
            "maxWindGust": [
                "55 MPH"
            ],
            "maxHailSize": [
                "0.25"
            ],
            "BLOCKCHANNEL": [
                "EAS",
                "NWEM",
                "CMAS"
            ],
            "EAS-ORG": [
                "WXR"
            ]
        }
    }
}
```

`parameters` is a nested object with no fixed set of keys. Different event types produce different contents, so flattening it into named attributes would make the mapping brittle.

## The JsonProperty

A `JsonProperty` carries an arbitrary JSON value unchanged (ETSI GS CIM 009 v1.9.1 clause 4.5.24). It serializes with `json` where a `Property` would have `value`. Use it for a JSON document, variable object, heterogeneous array, or other fragment that the entity does not need to interpret. Splitting such a value into attributes would either break when its shape changes or invent structure that is not in the source.

The mapping sets `type: "JsonProperty"` and names the object in `json`, the member that holds a `JsonProperty`'s payload:

```json5
rawParameters: {
    type: "JsonProperty",
    json: "{{ properties.parameters }}",
},
```

`{{ properties.parameters }}` follows a path into the record and resolves to the actual object, not a stringified copy. A `JsonProperty` keeps a structured value as it is, and decodes text that holds JSON, so the object is stored unchanged under `json`. Its inner keys are neither inspected nor renamed.

## Write the mapping

The complete mapping is in [alert.json5](alert.json5). Scalar alert fields become ordinary Properties, the two timestamps are read as `DateTime` values, the feature polygon passes through as a `GeoProperty`, and `parameters` becomes the `JsonProperty`:

```json5
{
    version: "v5",
    entities: {
        weatherAlert: {
            // The alert's own CAP identifier is stable across fetches, so it is the identity. Its
            // "urn:oid:..." separators are characters a URN path allows, so the identifier keeps them.
            id: "urn:ngsi-ld:WeatherAlert:{{ properties.id }}",
            type: "WeatherAlert",
            event: { value: "{{ properties.event }}" },
            severity: { value: "{{ properties.severity }}" },
            certainty: { value: "{{ properties.certainty }}" },
            urgency: { value: "{{ properties.urgency }}" },
            headline: { value: "{{ properties.headline }}" },
            areaDescription: { value: "{{ properties.areaDesc }}" },
            effective: {
                value: "{{ properties.effective }}",
                valueType: "DateTime",
            },
            expires: {
                value: "{{ properties.expires }}",
                valueType: "DateTime",
            },
            // The feature's polygon, passed straight through as the location. An alert that references
            // forecast zones instead of a polygon has a null geometry, so this attribute is simply left
            // out for those records.
            location: { type: "GeoProperty", value: "{{ geometry }}" },
            // The CAP "parameters" object is open-ended: its keys depend on the event type (a thunderstorm
            // alert carries maxWindGust and maxHailSize, a flood alert carries different keys entirely).
            // A JsonProperty keeps the whole object verbatim (ETSI GS CIM 009 v1.9.1 clause 4.5.24) rather
            // than forcing a fixed set of attributes onto a shape that varies row to row.
            rawParameters: {
                type: "JsonProperty",
                json: "{{ properties.parameters }}",
            },
        },
    },
}
```

The `id` is the alert's CAP identifier, `properties.id`, a `urn:oid:` string. Its dots and colons are characters a URN allows, so the template inserts it unchanged (ETSI GS CIM 009 v1.9.1 clause 4.5.1). `location` reads the feature `geometry` as a geometry. Alerts that reference forecast zones instead of a polygon have null geometry, so only `location` is omitted for those records.

## Run it

```bash
cassiopeia map \
    --input data/alerts.json \
    --mapping alert.json5 \
    --type geojson \
    --output out \
    --context none
```

The same run in a container mounts this directory at `/data` and makes it the working directory, so the paths do not change. For Podman, replace `docker` with `podman` and drop the `--user` line: rootless Podman already maps the container's root to your user.

```bash
docker run --rm \
    --user "$(id -u):$(id -g)" \
    --volume "$PWD:/data" \
    --workdir /data \
    ghcr.io/vela-tools/cassiopeia:v1.4.0 \
    map \
    --input data/alerts.json \
    --mapping alert.json5 \
    --type geojson \
    --output out \
    --context none
```

From the repository root, the runner downloads the dataset, runs the mapping, and checks the output in one step:

```bash
cargo run -- run 25
cargo run -- run 25 --runtime docker
```

The custom model needs no context or schema, so `--context none`. The run writes `out/WeatherAlert.json`, one entity per alert. With no published schema, every entity is written without a schema check, and the run counts that once per entity as `schema-absent`.

## Read the result

A thunderstorm-driven Special Weather Statement with its `parameters` intact under `json`:

```json
{
    "id": "urn:ngsi-ld:WeatherAlert:urn:oid:2.49.0.1.840.0.85e4c31af918b2713b69d590cdf8fac54100ce41.001.1",
    "type": "WeatherAlert",
    "event": {
        "type": "Property",
        "value": "Special Weather Statement"
    },
    "severity": {
        "type": "Property",
        "value": "Moderate"
    },
    "certainty": {
        "type": "Property",
        "value": "Observed"
    },
    "urgency": {
        "type": "Property",
        "value": "Expected"
    },
    "headline": {
        "type": "Property",
        "value": "Special Weather Statement issued August 26 at 2:13AM CDT by NWS Amarillo TX"
    },
    "areaDescription": {
        "type": "Property",
        "value": "Beaver"
    },
    "effective": {
        "type": "Property",
        "value": "2026-08-26T07:13:00Z",
        "valueType": "DateTime"
    },
    "expires": {
        "type": "Property",
        "value": "2026-08-26T07:45:00Z",
        "valueType": "DateTime"
    },
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Polygon",
            "coordinates": [
                [
                    [
                        -100.17,
                        36.56
                    ],
                    [
                        -100.0,
                        36.61
                    ],
                    [
                        -100.0,
                        36.94
                    ],
                    [
                        -100.26,
                        36.86
                    ],
                    [
                        -100.17,
                        36.56
                    ]
                ]
            ]
        }
    },
    "rawParameters": {
        "type": "JsonProperty",
        "json": {
            "AWIPSidentifier": [
                "SPSAMA"
            ],
            "WMOidentifier": [
                "WWUS84 KAMA 260713"
            ],
            "NWSheadline": [
                "A STRONG THUNDERSTORM WILL IMPACT SOUTHEASTERN BEAVER COUNTY THROUGH 245 AM CDT"
            ],
            "eventMotionDescription": [
                "2026-08-26T07:13:00-00:00...storm...333DEG...16KT...36.82,-100.04"
            ],
            "maxWindGust": [
                "55 MPH"
            ],
            "maxHailSize": [
                "0.25"
            ],
            "BLOCKCHANNEL": [
                "EAS",
                "NWEM",
                "CMAS"
            ],
            "EAS-ORG": [
                "WXR"
            ]
        }
    }
}
```

`rawParameters` carries every key in the source alert, including `maxWindGust`, `maxHailSize`, and the storm-motion vector. None needs its own mapping. A flood alert from the same run could contain completely different keys without requiring a mapping change. The timestamps were parsed to UTC and the polygon passed through as the location.

The polygon's positions are the source's, in reverse order. The alert feed winds its exterior ring clockwise; RFC 7946 clause 3.1.6 states the opposite as a producer requirement, so Cassiopeia rewinds every exterior ring it emits counterclockwise. See the [mapping guide](https://vela-tools.github.io/cassiopeia/docs/guides/mapping#geoproperty) for the geometry normalisation rules.

## When a JsonProperty, and when not

Use a `JsonProperty` when a value varies between records or is an opaque document that the consumer will parse. Prefer real attributes, a `Property` whose `value` is a structured object, as in the [GeoJSON Smart Data Model example](../03-geojson-smart-data-model/example.md), or top-level attributes when the structure is stable and should be queryable or validated. The inner keys of a `JsonProperty` are invisible to NGSI-LD queries and schemas. The [attribute-type reference](https://vela-tools.github.io/cassiopeia/docs/reference/ngsi-ld/attribute-types#jsonproperty) explains the distinction.
