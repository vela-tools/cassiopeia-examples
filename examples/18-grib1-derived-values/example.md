# Deriving weather values from a GRIB1 grid

> [!WARNING]
> At the time of the v1.4.0 release, in December 2026, the Slovenian Environment Agency's server, `meteo.arso.gov.si`, could not be reached at times from the project's scheduled runs on GitHub's machines, as on 7 December 2026, while it answered from elsewhere. If the download times out, try again later or from another network. The example itself is unchanged.

GRIB stores gridded weather data as one field per parameter. Temperature is in Kelvin, while wind is split into eastward and northward components. This example maps the [Slovenian Environment Agency (ARSO)](https://meteo.arso.gov.si/) INCA nowcast to `WeatherObserved` entities, then derives Celsius, wind speed, and wind direction for every grid cell.

It reuses the coordinate-derived `geohash` identity from [keeping same-named entities apart](../02-json-id-collision/example.md) and the `unitCode` qualifier from [units and a timestamped observation](../14-xml-unit-code/example.md).

> [!WARNING]
> This example decodes GRIB1 and therefore needs ecCodes. The prebuilt release binaries do not include it (`--no-default-features`), so they cannot run this example; the container image can. A source build with the default features compiles ecCodes itself and needs CMake, a C and C++ compiler, `git`, `libclang`, and OpenJPEG, as described in [Getting started](https://vela-tools.github.io/cassiopeia/docs/guides/getting-started#grib1-and-eccodes). The `grib_copy` and `grib_ls` tools used below come from a separate ecCodes install.

## Get the data

The commands below trim the file with ecCodes' command-line tools, so install them first (`brew install eccodes`, or the equivalent package for your platform). Cassiopeia does not need them to read the file.

The nowcast files roll over hourly. The commands fetch the newest archive, unpack its single GRIB member, and keep only the analysis step (`+0h`, forecast step `0`) with `grib_copy`:

```bash
BASE="https://meteo.arso.gov.si/uploads/probase/www/nowcast/data"
LATEST=$(curl -sS --fail --retry 3 --retry-delay 5 --retry-all-errors "$BASE/" | grep -oE 'nowcast_[0-9]{8}-[0-9]{4}\.zip' | head -1)
curl -sS --fail --retry 3 --retry-delay 5 --retry-all-errors "$BASE/$LATEST" -o data/nowcast.zip
unzip -p data/nowcast.zip > data/nowcast_full.grb
grib_copy -w stepRange=0 data/nowcast_full.grb data/nowcast.grb && rm data/nowcast_full.grb
```

The `nowcast_[0-9]{8}-...` pattern skips the `nowcast_30min_...` files. Each archive contains one `public_inca_*.grb`. The nowcast has seven lead times, steps `0` through `6`, over the same cells. Mapping all of them would create seven readings for each cell, so `stepRange=0` keeps only the analysis for the model's reference time.

## Get the schema

`WeatherObserved` is a published Smart Data Model. The mapping binds it with `dataModel: "dataModel.Weather/WeatherObserved"`, which also gives the entity its type ([Bind a Smart Data Model](https://vela-tools.github.io/cassiopeia/docs/guides/mapping#bind-a-smart-data-model)). Download the catalog once:

```bash
cassiopeia sdm download
```

## The record shape

`grib_ls` shows the three parameters in the trimmed file, each on its own vertical level:

```text
shortName   name                        level   typeOfLevel        stepRange
2t          2 metre temperature         2       heightAboveGround  0
10u         10 metre U wind component   10      heightAboveGround  0
10v         10 metre V wind component   10      heightAboveGround  0
```

Temperature is in Kelvin. The two wind fields are the eastward (`u`) and northward (`v`) components of the wind vector, in metres per second. All three cover the same 401 by 301 Lambert grid, or 120,701 cells.

## The wide model

A GRIB file stores one field per parameter, while an observation entity needs co-located parameters together. Cassiopeia groups fields that share a grid, level, and time, then emits one record per grid cell with one column per parameter. A cell's record looks like this:

```json
{
    "latitude": 46.06697164994321,
    "longitude": 14.518358996067146,
    "level_type": "height_above_ground",
    "level": 10,
    "referenceTime": "2026-11-11T10:00:00+00:00",
    "forecastTime": "2026-11-11T10:00:00+00:00",
    "wind_u": -0.5100002288818359,
    "wind_v": -0.6900005340576172
}
```

The parameter keys use Cassiopeia's canonical `snake_case` names, such as `wind_u`, `wind_v`, and `temperature`, so templates can read them directly without `this[...]`. The vertical level becomes `level_type` and a numeric `level`; `latitude` and `longitude` are ready to form a GeoJSON point.

## Deriving wind from components

The file stores wind components, not speed or direction. Speed is the vector's magnitude. Direction is its meteorological bearing, named for the direction the wind blows _from_. Cassiopeia provides helpers for both calculations:

```json5
windSpeed: {
    value: "{% if wind_u is defined %}{{ wind_speed(u=wind_u, v=wind_v) }}{% endif %}",
    unitCode: "MTS",
},
windDirection: {
    value: "{% if wind_u is defined %}{{ wind_direction(u=wind_u, v=wind_v) }}{% endif %}",
    as: "integer",
    unitCode: "DD",
},
```

`wind_speed` is an alias for the `hypot(x, y)` magnitude helper. `wind_direction` uses the `bearing(east, north, convention)` helper with the `from` convention. A template whose whole output is one expression keeps that expression's type ([Keep a value's type](https://vela-tools.github.io/cassiopeia/docs/guides/templates#keep-a-values-type)), so the speed is written as a number with no `as`. The bearing has a fraction, so `as: "integer"` writes whole degrees. The same helpers work for currents or any quantity represented by orthogonal components. `MTS` is the Common Code for metre per second and `DD` for degree, as in [the unit-code example](../14-xml-unit-code/example.md).

## Kelvin to Celsius

Temperature needs only one calculation: subtract `273.15` in the template to convert Kelvin to Celsius. The `| float` keeps the value numeric before the subtraction, and the result is written as a number:

```json5
temperature: {
    value: "{% if temperature is defined %}{{ temperature | float - 273.15 }}{% endif %}",
    unitCode: "CEL",
},
```

`CEL` is the Common Code for degrees Celsius.

## Merging two levels into one observation

Temperature is measured at two metres and wind at ten. Since level identifies a grid slice, a cell's temperature and wind arrive as separate records, each with only its own parameters. Both records resolve to the same entity `id`, built from the geohash of the cell's coordinates.

```json5
id: "urn:ngsi-ld:WeatherObserved:{{ geohash(lat=latitude, lon=longitude) }}",
```

Records with the same `id` merge into one entity, so a cell's temperature and wind records become one `WeatherObserved`. Each derived attribute has an `{% if ... is defined %}` guard. The temperature record omits wind fields, and the wind record omits temperature; after the merge, the entity contains all values from both records.

## Run it

This is a single source file, so the run needs no manifest:

```bash
cassiopeia map \
    --input data/nowcast.grb \
    --mapping weather.json5 \
    --type grib \
    --output out \
    --context none \
    --validation-mode fail-when-schema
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
    --input data/nowcast.grb \
    --mapping weather.json5 \
    --type grib \
    --output out \
    --context none \
    --validation-mode fail-when-schema
```

From the repository root, the runner downloads the dataset, runs the mapping, and checks the output in one step:

```bash
cargo run -- run 18
cargo run -- run 18 --runtime docker
```

This produces a large file: `out/WeatherObserved.json` contains 120,701 `WeatherObserved` entities, one per grid cell.

## Read the result

One cell, near Ljubljana, carries the derived quantities with their units:

```json
{
    "id": "urn:ngsi-ld:WeatherObserved:u24q465zw",
    "type": "WeatherObserved",
    "location": {
        "type": "GeoProperty",
        "value": {
            "type": "Point",
            "coordinates": [
                14.518358996067146,
                46.06697164994321
            ]
        }
    },
    "dateObserved": {
        "type": "Property",
        "value": "2026-11-11T10:00:00Z",
        "valueType": "DateTime"
    },
    "temperature": {
        "type": "Property",
        "value": 9.659814453125023,
        "unitCode": "CEL"
    },
    "windSpeed": {
        "type": "Property",
        "value": 0.8580215442862271,
        "unitCode": "MTS"
    },
    "windDirection": {
        "type": "Property",
        "value": 36,
        "unitCode": "DD"
    }
}
```

The GRIB file stored none of these three values directly. Temperature comes from Kelvin subtraction, while speed and direction come from `u` and `v`. The entity passes the `WeatherObserved` schema with its `id`, `type`, `dateObserved`, `location`, and unit-coded readings.
