use std::convert::Infallible;

use super::model::{
    AirComfortRoomMetric, DeviceMetric, HomeStateApiResponse, WeatherApiResponse, ZoneStateResponse,
};

use hyper::{header::CONTENT_TYPE, Body, Request, Response};
use lazy_static::lazy_static;
use log::info;
use prometheus::{Encoder, GaugeVec, TextEncoder};

lazy_static! {
    pub static ref ACTIVITY_HEATING_POWER: GaugeVec = register_gauge_vec!(
        "tado_activity_heating_power_percentage",
        "The % of heating power in a specific zone.",
        &["zone", "type"]
    )
    .unwrap();
    pub static ref ACTIVITY_AC_POWER: GaugeVec = register_gauge_vec!(
        "tado_activity_ac_power_value",
        "The value of ac power in a specific zone.",
        &["zone", "type"]
    )
    .unwrap();
    pub static ref SETTING_POWER: GaugeVec = register_gauge_vec!(
        "tado_setting_power_value",
        "The value of the power setting (1.0 = ON, 0.0 = OFF) in a specific zone.",
        &["zone", "type"]
    )
    .unwrap();
    pub static ref SETTING_TEMPERATURE: GaugeVec = register_gauge_vec!(
        "tado_setting_temperature_value",
        "The temperature of a specific zone in celsius degres.",
        &["zone", "type", "unit"]
    )
    .unwrap();
    pub static ref SENSOR_TEMPERATURE: GaugeVec = register_gauge_vec!(
        "tado_sensor_temperature_value",
        "The temperature of a specific zone in celsius degres.",
        &["zone", "type", "unit"]
    )
    .unwrap();
    pub static ref SENSOR_HUMIDITY_PERCENTAGE: GaugeVec = register_gauge_vec!(
        "tado_sensor_humidity_percentage",
        "The % of humidity in a specific zone.",
        &["zone", "type"]
    )
    .unwrap();
    pub static ref WEATHER_SOLAR_INTENSITY: GaugeVec = register_gauge_vec!(
        "weather_solar_intensity",
        "Solar intensity outside the house.",
        &[]
    )
    .unwrap();
    pub static ref WEATHER_OUTSIDE_TEMPERATURE: GaugeVec = register_gauge_vec!(
        "weather_outside_temperature",
        "Temperature outside the house.",
        &["unit"]
    )
    .unwrap();
    pub static ref SENSOR_WINDOW_OPENED: GaugeVec = register_gauge_vec!(
        "tado_sensor_window_opened",
        "1 if the sensor detected a window is open, 0 otherwise.",
        &["zone", "type"]
    )
    .unwrap();
    pub static ref ZONE_CONNECTION_STATE: GaugeVec = register_gauge_vec!(
        "tado_zone_connection_state",
        "1 if the zone is connected/online, 0 otherwise.",
        &["zone", "type"]
    )
    .unwrap();
    pub static ref ZONE_OVERLAY_ACTIVE: GaugeVec = register_gauge_vec!(
        "tado_zone_overlay_active",
        "1 if manual control/overlay is active in a specific zone, 0 if following schedule.",
        &["zone", "type"]
    )
    .unwrap();
    pub static ref HOME_PRESENCE: GaugeVec = register_gauge_vec!(
        "tado_home_presence",
        "1 if home presence is HOME, 0 if AWAY.",
        &[]
    )
    .unwrap();
    pub static ref HOME_PRESENCE_LOCKED: GaugeVec = register_gauge_vec!(
        "tado_home_presence_locked",
        "1 if home presence is manually locked, 0 otherwise.",
        &[]
    )
    .unwrap();
    pub static ref DEVICE_BATTERY_LOW: GaugeVec = register_gauge_vec!(
        "tado_device_battery_low",
        "1 if device battery is LOW, 0 if NORMAL.",
        &["zone", "device_type", "device"]
    )
    .unwrap();
    pub static ref DEVICE_CONNECTED: GaugeVec = register_gauge_vec!(
        "tado_device_connected",
        "1 if device is connected, 0 otherwise.",
        &["zone", "device_type", "device"]
    )
    .unwrap();
    pub static ref DEVICE_TEMPERATURE_OFFSET: GaugeVec = register_gauge_vec!(
        "tado_device_temperature_offset_celsius",
        "Configured temperature offset in celsius for a device.",
        &["zone", "device_type", "device"]
    )
    .unwrap();
    pub static ref AIR_COMFORT_TEMPERATURE_LEVEL: GaugeVec = register_gauge_vec!(
        "tado_air_comfort_temperature_level",
        "Air comfort temperature level (-1 = COLD, 0 = COMFY, 1 = WARM).",
        &["zone"]
    )
    .unwrap();
    pub static ref AIR_COMFORT_HUMIDITY_LEVEL: GaugeVec = register_gauge_vec!(
        "tado_air_comfort_humidity_level",
        "Air comfort humidity level (-1 = DRY, 0 = COMFY, 1 = HUMID).",
        &["zone"]
    )
    .unwrap();
    pub static ref API_RATELIMIT_REMAINING: GaugeVec = register_gauge_vec!(
        "tado_api_ratelimit_remaining",
        "Remaining daily Tado API requests reported by the ratelimit HTTP header.",
        &[]
    )
    .unwrap();
}

pub fn set_zones(zones: Vec<ZoneStateResponse>) {
    for zone in zones {
        let device_type: String = zone.state_response.setting.deviceType;

        if let Some(power) = zone.state_response.setting.power.as_deref() {
            SETTING_POWER
                .with_label_values(&[zone.name.as_str(), device_type.as_str()])
                .set(if power == "ON" { 1.0 } else { 0.0 });
            info!(
                "-> {} ({}) -> setting power: {}",
                zone.name,
                device_type.as_str(),
                power
            );
        }

        // The setting temperature may be null in the API response, if the
        // zone's heating mode is turned off. Its series are then removed:
        // keeping them would expose the last temperature set as still active.
        if let Some(setting_temperature) = zone.state_response.setting.temperature {
            // setting temperature
            let value: f64 = setting_temperature.celsius;
            SETTING_TEMPERATURE
                .with_label_values(&[zone.name.as_str(), device_type.as_str(), "celsius"])
                .set(value);
            info!(
                "-> {} ({}) -> setting temperature (celsius): {}",
                zone.name,
                device_type.as_str(),
                value
            );

            let value: f64 = setting_temperature.fahrenheit;
            SETTING_TEMPERATURE
                .with_label_values(&[zone.name.as_str(), device_type.as_str(), "fahrenheit"])
                .set(value);
            info!(
                "-> {} ({}) -> setting temperature (fahrenheit): {}",
                zone.name,
                device_type.as_str(),
                value
            );
        } else {
            for unit in ["celsius", "fahrenheit"] {
                // An error only means that the series does not exist yet.
                let _ = SETTING_TEMPERATURE.remove_label_values(&[
                    zone.name.as_str(),
                    device_type.as_str(),
                    unit,
                ]);
            }
            info!(
                "-> {} ({}) -> setting temperature (celsius): Off",
                zone.name,
                device_type.as_str()
            );
            info!(
                "-> {} ({}) -> setting temperature (fahrenheit): Off",
                zone.name,
                device_type.as_str()
            );
        }

        // If openWindowDetected is not None, this means that a window is open.
        if zone.state_response.openWindow.is_some() {
            info!(
                "-> {} ({}) -> window opened: {}",
                zone.name,
                device_type.as_str(),
                true
            );
            SENSOR_WINDOW_OPENED
                .with_label_values(&[zone.name.as_str(), device_type.as_str()])
                .set(1.0);
        } else {
            info!(
                "-> {} ({}) -> window opened: {}",
                zone.name,
                device_type.as_str(),
                false
            );
            SENSOR_WINDOW_OPENED
                .with_label_values(&[zone.name.as_str(), device_type.as_str()])
                .set(0.0);
        }

        // zone connection state (tado° X reports CONNECTED, V3 reports ONLINE)
        if let Some(link) = zone.state_response.link {
            let connected = if link.state == "ONLINE" || link.state == "CONNECTED" {
                1.0
            } else {
                0.0
            };
            ZONE_CONNECTION_STATE
                .with_label_values(&[zone.name.as_str(), device_type.as_str()])
                .set(connected);
        }

        // manual overlay state
        let overlay_active = if zone.state_response.overlayType.is_some() {
            1.0
        } else {
            0.0
        };
        ZONE_OVERLAY_ACTIVE
            .with_label_values(&[zone.name.as_str(), device_type.as_str()])
            .set(overlay_active);

        // sensor temperature
        if let Some(inside_temperature) = zone.state_response.sensorDataPoints.insideTemperature {
            // celsius
            let value: f64 = inside_temperature.celsius;
            SENSOR_TEMPERATURE
                .with_label_values(&[zone.name.as_str(), device_type.as_str(), "celsius"])
                .set(value);
            info!(
                "-> {} ({}) -> sensor temperature (celsius): {}",
                zone.name,
                device_type.as_str(),
                value
            );

            // fahrenheit
            let value: f64 = inside_temperature.fahrenheit;
            SENSOR_TEMPERATURE
                .with_label_values(&[zone.name.as_str(), device_type.as_str(), "fahrenheit"])
                .set(value);
            info!(
                "-> {} ({}) -> sensor temperature (fahrenheit): {}",
                zone.name,
                device_type.as_str(),
                value
            );
        }

        // sensor humidity
        if let Some(humidity) = zone.state_response.sensorDataPoints.humidity {
            let value: f64 = humidity.percentage;
            SENSOR_HUMIDITY_PERCENTAGE
                .with_label_values(&[zone.name.as_str(), device_type.as_str()])
                .set(value);
            info!(
                "-> {} ({}) -> sensor humidity: {}%",
                zone.name,
                device_type.as_str(),
                value
            );
        }

        // heating power
        if let Some(heating_power) = zone.state_response.activityDataPoints.heatingPower {
            let value: f64 = heating_power.percentage;
            ACTIVITY_HEATING_POWER
                .with_label_values(&[zone.name.as_str(), device_type.as_str()])
                .set(value);
            info!(
                "-> {} ({}) -> heating power: {}%",
                zone.name,
                device_type.as_str(),
                value
            );
        }

        // ac power
        if let Some(ac_power) = zone.state_response.activityDataPoints.acPower {
            let value: f64 = match ac_power.value.as_str() {
                "ON" => 1.0,
                "OFF" => 0.0,
                _ => 0.0,
            };

            ACTIVITY_AC_POWER
                .with_label_values(&[zone.name.as_str(), device_type.as_str()])
                .set(value);
            info!(
                "-> {} ({}) -> ac power: {}",
                zone.name,
                device_type.as_str(),
                value
            );
        }
    }
}

pub fn set_weather(weather_response: Option<WeatherApiResponse>) {
    if let Some(weather) = weather_response {
        // setting solar intensity
        let solar_intensity_percentage = weather.solarIntensity.percentage;

        WEATHER_SOLAR_INTENSITY
            .with_label_values::<&str>(&[])
            .set(weather.solarIntensity.percentage);
        info!(
            "-> setting solar intensity (percentage): {}",
            solar_intensity_percentage
        );

        // setting outside temperature
        let outside_temperature_celsius = weather.outsideTemperature.celsius;
        let outside_temperature_fahrenheit = weather.outsideTemperature.fahrenheit;

        WEATHER_OUTSIDE_TEMPERATURE
            .with_label_values(&["celsius"])
            .set(outside_temperature_celsius);
        info!(
            "-> setting outside temperature (celsius): {}",
            outside_temperature_celsius
        );

        WEATHER_OUTSIDE_TEMPERATURE
            .with_label_values(&["fahrenheit"])
            .set(outside_temperature_fahrenheit);
        info!(
            "-> setting outside temperature (fahrenheit): {}",
            outside_temperature_fahrenheit
        );
    }
}

pub fn set_home_state(state: Option<HomeStateApiResponse>) {
    if let Some(s) = state {
        let present = if s.presence == "HOME" { 1.0 } else { 0.0 };
        HOME_PRESENCE.with_label_values::<&str>(&[]).set(present);
        info!("-> home presence: {} ({})", s.presence, present);

        if let Some(locked) = s.presenceLocked {
            HOME_PRESENCE_LOCKED
                .with_label_values::<&str>(&[])
                .set(if locked { 1.0 } else { 0.0 });
        }
    }
}

pub fn set_devices(devices: Vec<DeviceMetric>) {
    for dev in devices {
        let labels = [
            dev.zone.as_str(),
            dev.device_type.as_str(),
            dev.device.as_str(),
        ];
        if let Some(conn) = dev.connected {
            DEVICE_CONNECTED
                .with_label_values(&labels)
                .set(if conn { 1.0 } else { 0.0 });
        }
        if let Some(low) = dev.battery_low {
            DEVICE_BATTERY_LOW
                .with_label_values(&labels)
                .set(if low { 1.0 } else { 0.0 });
        }
        if let Some(offset) = dev.temperature_offset_celsius {
            DEVICE_TEMPERATURE_OFFSET
                .with_label_values(&labels)
                .set(offset);
        }
    }
}

pub fn set_air_comfort(rooms: Vec<AirComfortRoomMetric>) {
    for r in rooms {
        if let Some(t) = r.temperature_level {
            AIR_COMFORT_TEMPERATURE_LEVEL
                .with_label_values(&[r.zone.as_str()])
                .set(t);
        }
        if let Some(h) = r.humidity_level {
            AIR_COMFORT_HUMIDITY_LEVEL
                .with_label_values(&[r.zone.as_str()])
                .set(h);
        }
    }
}

pub fn set_ratelimit_remaining(remaining: Option<f64>) {
    if let Some(val) = remaining {
        API_RATELIMIT_REMAINING
            .with_label_values::<&str>(&[])
            .set(val);
    }
}

pub async fn renderer(_req: Request<Body>) -> Result<Response<Body>, Infallible> {
    let metrics = prometheus::gather();
    let mut buffer = vec![];

    let encoder = TextEncoder::new();
    encoder.encode(&metrics, &mut buffer).unwrap();

    let response = Response::builder()
        .status(200)
        .header(CONTENT_TYPE, encoder.format_type())
        .body(Body::from(buffer))
        .unwrap();

    Ok(response)
}

#[cfg(test)]
mod tests {
    use crate::tado::model::{
        WeatherOutsideTemperatureApiResponse, WeatherSolarIntensityApiResponse,
        ZoneStateActivityDataPointsApiResponse, ZoneStateApiResponse, ZoneStateLinkApiResponse,
        ZoneStateSensorDataPointsApiResponse, ZoneStateSettingApiResponse,
        ZoneStateSettingTemperatureApiResponse,
    };

    use super::*;

    fn weather_metrics() -> Vec<prometheus::proto::MetricFamily> {
        prometheus::gather()
            .into_iter()
            .filter(|family| family.name().starts_with("weather_"))
            .collect()
    }

    fn zone(name: &str, power: &str, celsius: Option<f64>) -> ZoneStateResponse {
        ZoneStateResponse {
            name: name.to_string(),
            state_response: ZoneStateApiResponse {
                setting: ZoneStateSettingApiResponse {
                    deviceType: "HOT_WATER".to_string(),
                    power: Some(power.to_string()),
                    temperature: celsius.map(|celsius| ZoneStateSettingTemperatureApiResponse {
                        celsius,
                        fahrenheit: celsius * 1.8 + 32.0,
                    }),
                },
                activityDataPoints: ZoneStateActivityDataPointsApiResponse {
                    heatingPower: None,
                    acPower: None,
                },
                sensorDataPoints: ZoneStateSensorDataPointsApiResponse {
                    insideTemperature: None,
                    humidity: None,
                },
                openWindow: None,
                link: Some(ZoneStateLinkApiResponse {
                    state: "ONLINE".to_string(),
                }),
                overlayType: None,
            },
        }
    }

    #[test]
    fn test_set_zones_power_off_removes_setting_temperature() {
        let setting_temperature_series = || {
            prometheus::gather()
                .iter()
                .filter(|family| family.name() == "tado_setting_temperature_value")
                .flat_map(|family| family.get_metric().iter())
                .filter(|metric| metric.get_label().iter().any(|l| l.value() == "Boiler"))
                .count()
        };

        // A zone that was never on has no series to remove.
        set_zones(vec![zone("Boiler", "OFF", None)]);
        assert_eq!(setting_temperature_series(), 0);

        set_zones(vec![zone("Boiler", "ON", Some(50.0))]);
        assert_eq!(
            SETTING_POWER
                .with_label_values(&["Boiler", "HOT_WATER"])
                .get(),
            1.0
        );
        assert_eq!(
            ZONE_CONNECTION_STATE
                .with_label_values(&["Boiler", "HOT_WATER"])
                .get(),
            1.0
        );
        assert_eq!(
            ZONE_OVERLAY_ACTIVE
                .with_label_values(&["Boiler", "HOT_WATER"])
                .get(),
            0.0
        );
        assert_eq!(setting_temperature_series(), 2);

        set_zones(vec![zone("Boiler", "OFF", None)]);
        assert_eq!(
            SETTING_POWER
                .with_label_values(&["Boiler", "HOT_WATER"])
                .get(),
            0.0
        );
        assert_eq!(setting_temperature_series(), 0);
    }

    // The Prometheus registry is global: both scenarios live in a single test so
    // that they cannot race when the test harness runs on several threads.
    #[test]
    fn test_set_weather() {
        /*
        GIVEN no weather response
        WHEN set_weather is called
        THEN the metrics are not set
        */
        set_weather(None);
        assert_eq!(weather_metrics().len(), 0);

        /*
        GIVEN a weather response
        WHEN set_weather is called
        THEN the metrics are set
        */

        // GIVEN
        let weather_response = WeatherApiResponse {
            solarIntensity: WeatherSolarIntensityApiResponse { percentage: 100.0 },
            outsideTemperature: WeatherOutsideTemperatureApiResponse {
                celsius: 20.0,
                fahrenheit: 68.0,
            },
        };

        // WHEN
        set_weather(Some(weather_response));

        // THEN
        // Check metrics
        let metrics = weather_metrics();

        assert_eq!(metrics.len(), 2);
        assert_eq!(metrics[0].name(), "weather_outside_temperature");
        assert_eq!(metrics[1].name(), "weather_solar_intensity");

        // Check outside temperature metric
        let outside_temperature_metric = metrics[0].get_metric();

        assert_eq!(outside_temperature_metric.len(), 2);

        let outside_temp_celsius = &outside_temperature_metric[0];
        let outside_temp_fahrenheit = &outside_temperature_metric[1];

        assert_eq!(outside_temp_celsius.get_label().len(), 1);
        assert_eq!(outside_temp_celsius.get_label()[0].name(), "unit");
        assert_eq!(outside_temp_celsius.get_label()[0].value(), "celsius");
        assert_eq!(outside_temp_celsius.get_gauge().value(), 20.0);
        assert_eq!(outside_temp_fahrenheit.get_label().len(), 1);
        assert_eq!(outside_temp_fahrenheit.get_label()[0].name(), "unit");
        assert_eq!(outside_temp_fahrenheit.get_label()[0].value(), "fahrenheit");
        assert_eq!(outside_temp_fahrenheit.get_gauge().value(), 68.0);

        // Check solar intensity metric
        let solar_intensity_metric = metrics[1].get_metric();

        assert_eq!(solar_intensity_metric.len(), 1);
        assert_eq!(solar_intensity_metric[0].get_gauge().value(), 100.0);
    }

    #[test]
    fn test_set_optional_metrics() {
        set_home_state(Some(HomeStateApiResponse {
            presence: "HOME".to_string(),
            presenceLocked: Some(true),
        }));
        assert_eq!(HOME_PRESENCE.with_label_values::<&str>(&[]).get(), 1.0);
        assert_eq!(
            HOME_PRESENCE_LOCKED.with_label_values::<&str>(&[]).get(),
            1.0
        );

        set_devices(vec![DeviceMetric {
            zone: "Office".to_string(),
            device_type: "RU04".to_string(),
            device: "RU04#1".to_string(),
            connected: Some(true),
            battery_low: Some(false),
            temperature_offset_celsius: Some(-0.5),
        }]);
        assert_eq!(
            DEVICE_CONNECTED
                .with_label_values(&["Office", "RU04", "RU04#1"])
                .get(),
            1.0
        );
        assert_eq!(
            DEVICE_BATTERY_LOW
                .with_label_values(&["Office", "RU04", "RU04#1"])
                .get(),
            0.0
        );
        assert_eq!(
            DEVICE_TEMPERATURE_OFFSET
                .with_label_values(&["Office", "RU04", "RU04#1"])
                .get(),
            -0.5
        );

        set_air_comfort(vec![AirComfortRoomMetric {
            zone: "Office".to_string(),
            temperature_level: Some(0.0),
            humidity_level: Some(-1.0),
        }]);
        assert_eq!(
            AIR_COMFORT_TEMPERATURE_LEVEL
                .with_label_values(&["Office"])
                .get(),
            0.0
        );
        assert_eq!(
            AIR_COMFORT_HUMIDITY_LEVEL
                .with_label_values(&["Office"])
                .get(),
            -1.0
        );

        set_ratelimit_remaining(Some(850.0));
        assert_eq!(
            API_RATELIMIT_REMAINING.with_label_values::<&str>(&[]).get(),
            850.0
        );
    }
}
