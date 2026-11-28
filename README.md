# Tado° Prometheus Exporter

[![Push on branch](https://github.com/eko/tado-exporter/actions/workflows/master.yml/badge.svg)](https://github.com/eko/tado-exporter/actions/workflows/master.yml)

This is a Prometheus exporter for [tado°](https://www.tado.com/) thermostatic handles. Both tado° V3/V3+ and tado° X homes are supported, the generation is detected automatically.

![Grafana dashboard](https://raw.githubusercontent.com/eko/tado-exporter/master/misc/screenshot.jpg)

## Prerequisites

In case you want to develop on this project, you will need:

* [Rust](https://www.rust-lang.org/)

If you just want to use it, you need nothing apart download and run the binary file in the next step.

## Installation

### Download binary

You can download the latest version of the binary built for your architecture here:

* Architecture **x86_64** [
    [Linux](https://github.com/eko/tado-exporter/releases/latest/download/tado-exporter-x86_64-unknown-linux-gnu.tar.gz)
]
* Architecture **arm** [
    [Linux](https://github.com/eko/tado-exporter/releases/latest/download/tado-exporter-arm-unknown-linux-gnueabihf.tar.gz)
]
* Architecture **armv7** [
    [Linux](https://github.com/eko/tado-exporter/releases/latest/download/tado-exporter-armv7-unknown-linux-gnueabihf.tar.gz)
]

### Using Docker

The exporter is also available as a [Docker image](https://hub.docker.com/r/ekofr/tado-exporter).
You can run it using the following example and pass configuration environment variables:

```
$ docker run \
  -p '9898:9898' \
  -v ./tado-data:/data \
  -e EXPORTER_TOKEN_FILE=/data/tokens.json \
  ekofr/tado-exporter:latest
```

The volume is only needed to keep the tokens across restarts (see `EXPORTER_TOKEN_FILE` below). Mount a directory rather than a single file, so that the token file can be replaced atomically.

### From sources

Optionally, you can download and build it from the sources. You have to retrieve the project sources by using one of the following way:
```bash
$ git clone https://github.com/eko/tado-exporter
```

Then, just build the binary:

```
$ cargo build --release
```

## Usage

In order to run the exporter, type the following command (arguments are optional):

```bash
$ export EXPORTER_TICKER=10
$ ./tado-exporter
--- tado° exporter configuration ---
Ticker seconds: 10
Client ID: 1bb50063-6b0c-4d11-bd99-387f4a91cc46
------------------------------------
[2025-07-01T10:28:03Z INFO  tado_exporter] starting tado° exporter on address: 0.0.0.0:9898
[2025-07-01T10:28:03Z INFO  tado_exporter::tado::client] Started device authentication flow with URL https://login.tado.com/oauth2/device?user_code=PTZ9BQ
[2025-07-01T10:28:03Z INFO  tado_exporter::tado::client] Device authentication flow still pending, will retry
[2025-07-01T10:28:08Z INFO  tado_exporter::tado::client] Device authentication flow still pending, will retry
...
```

At this point you will need to visit the provided URL (in this case, `https://login.tado.com/oauth2/device?user_code=PTZ9BQ`) in your browser and login to authorise the exporter on your behalf. By default, tokens are only kept in memory, so this step has to be repeated every time the exporter starts. If `EXPORTER_TOKEN_FILE` is set, they are saved to that file (readable only by its owner) and reused on the next start. This file grants access to your tado° account: keep it private.

Once that is done, then exporting should begin:

```
[2025-07-01T10:30:44Z INFO  tado_exporter::tado::client] Device authentication flow completed
[2025-07-01T10:30:44Z INFO  tado_exporter] waiting for the first tick in 10 seconds...
[2025-07-01T10:30:54Z INFO  tado_exporter::tado::client] retrieving zone details for Study...
[2025-07-01T10:30:54Z INFO  tado_exporter::tado::client] retrieving zone details for Entrance Hall...
[2025-07-01T10:30:54Z INFO  tado_exporter::tado::client] retrieving zone details for Master Bedroom...
[2025-07-01T10:30:54Z INFO  tado_exporter::tado::client] retrieving zone details for Living Room...
```

Once the exporter is running, you also have to update your `prometheus.yml` configuration to let it scrape the exporter:

```yaml
scrape_configs:
  - job_name: 'tado'
    static_configs:
      - targets: ['localhost:9898']
```

## Available environment variables

| Environment variable name    | Description                                                                                |
|:----------------------------:|--------------------------------------------------------------------------------------------|
| EXPORTER_CLIENT_ID     | Optional. This represent the OAuth2 client ID used to authenticate, default value should be kept |
| EXPORTER_TICKER        | Optional (default: 10). This represent the number of seconds the exporter will look for new data |
| EXPORTER_TOKEN_FILE    | Optional. Path of a file to persist the OAuth2 tokens across restarts, kept in memory only when unset |
| EXPORTER_COLLECT_WEATHER     | Optional (default: true). Collect the weather metrics (+1 API request per tick) |
| EXPORTER_COLLECT_PRESENCE    | Optional (default: false). Collect the home presence (+1 API request per tick). It reveals when nobody is home: do not expose the exporter publicly |
| EXPORTER_COLLECT_DEVICES     | Optional (default: false). Collect the devices battery and connection state (+1 API request per tick) |
| EXPORTER_COLLECT_AIR_COMFORT | Optional (default: false). Collect the air comfort levels, V3/V3+ only (+1 API request per tick) |
| EXPORTER_COLLECT_RATELIMIT   | Optional (default: false). Expose the remaining daily API requests, read from the responses (no extra request) |
| RUST_LOG               | Optional (default: info). This describes the log level (see https://docs.rs/env_logger/)         |

## Available Prometheus metrics

| Metric name                  | Description                                                                                |
|:----------------------------:|--------------------------------------------------------------------------------------------|
| tado_activity_ac_power_value           | This represent the value (1.0 = ON, 0.0 = OFF) of ac power for every zone        |
| tado_activity_heating_power_percentage | This represent the % of heating power for every zone                             |
| tado_setting_power_value               | This represent the value (1.0 = ON, 0.0 = OFF) of the power setting of a zone    |
| tado_setting_temperature_value         | This represent the current temperature you asked/programmed in a zone, not exposed while the zone is OFF |
| tado_sensor_temperature_value          | This represent the current temperature detected by sensor in a zone              |
| tado_sensor_humidity_percentage        | This represent the current humidity % detected by sensor in a zone               |
| tado_sensor_window_opened              | This represent whether an open window is detected (1.0) or not (0.0) in a zone   |
| tado_zone_connection_state             | This represent whether a zone is connected (1.0) or not (0.0)                    |
| tado_zone_overlay_active               | This represent whether a manual overlay is active (1.0) or the schedule is followed (0.0) in a zone |
| tado_home_presence                     | This represent whether the home presence is HOME (1.0) or AWAY (0.0), with `EXPORTER_COLLECT_PRESENCE` |
| tado_home_presence_locked              | This represent whether the home presence is manually locked (1.0) or not (0.0), with `EXPORTER_COLLECT_PRESENCE` |
| tado_device_battery_low                | This represent whether the battery of a device is low (1.0) or not (0.0), with `EXPORTER_COLLECT_DEVICES` |
| tado_device_connected                  | This represent whether a device is connected (1.0) or not (0.0), with `EXPORTER_COLLECT_DEVICES` |
| tado_device_temperature_offset_celsius | This represent the temperature offset of a device, tado° X only, with `EXPORTER_COLLECT_DEVICES` |
| tado_air_comfort_temperature_level     | This represent the comfort temperature level of a zone (-1 = COLD, 0 = COMFY, 1 = WARM), with `EXPORTER_COLLECT_AIR_COMFORT` |
| tado_air_comfort_humidity_level        | This represent the comfort humidity level of a zone (-1 = DRY, 0 = COMFY, 1 = HUMID), with `EXPORTER_COLLECT_AIR_COMFORT` |
| tado_api_ratelimit_remaining           | This represent the remaining daily tado° API requests, with `EXPORTER_COLLECT_RATELIMIT` |
| weather_solar_intensity                | This represent the solar intensity % outside the house, with `EXPORTER_COLLECT_WEATHER` |
| weather_outside_temperature            | This represent the temperature outside the house, with `EXPORTER_COLLECT_WEATHER` |

## Community welcome

Please feel free to contribute to this project in order to make it evolve. You're very welcome.
