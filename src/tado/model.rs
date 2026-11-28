use std::fmt;

use serde_derive::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct AuthStartResponse {
    pub device_code: String,
    pub expires_in: u64,
    pub interval: u64,
    pub verification_uri_complete: String,
}

impl fmt::Debug for AuthStartResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthStartResponse")
            .field("device_code", &"<redacted>")
            .field("expires_in", &self.expires_in)
            .field("interval", &self.interval)
            .field("verification_uri_complete", &self.verification_uri_complete)
            .finish()
    }
}

#[derive(Deserialize, Debug)]
pub struct AuthTokensErrorResponse {
    pub error: String,
}

#[derive(Deserialize, Serialize)]
pub struct AuthTokensResponse {
    pub access_token: String,
    pub expires_in: u64,
    pub refresh_token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
}

impl fmt::Debug for AuthTokensResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthTokensResponse")
            .field("access_token", &"<redacted>")
            .field("expires_in", &self.expires_in)
            .field("refresh_token", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

#[derive(Deserialize, Debug)]
pub struct MeApiResponse {
    pub homes: Vec<HomesApiResponse>,
}

#[derive(Deserialize, Debug)]
pub struct HomesApiResponse {
    pub id: i32,
}

#[derive(Deserialize, Debug)]
pub struct HomeInfoApiResponse {
    pub generation: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeGeneration {
    PreLineX,
    LineX,
}

impl HomeGeneration {
    pub fn from_api(generation: Option<&str>) -> Self {
        match generation {
            Some("LINE_X") => HomeGeneration::LineX,
            _ => HomeGeneration::PreLineX,
        }
    }
}

#[derive(Deserialize, Debug, Clone)]
pub struct ZonesApiResponse {
    pub id: i32,
    pub name: String,
    #[serde(default)]
    pub devices: Vec<V2DeviceApiResponse>,
}

#[derive(Deserialize, Debug, Clone, PartialEq)]
#[allow(non_snake_case)]
pub struct V2DeviceApiResponse {
    pub deviceType: String,
    #[serde(default)]
    pub serialNo: Option<String>,
    #[serde(default)]
    pub connectionState: Option<V2ConnectionState>,
    #[serde(default)]
    pub batteryState: Option<String>,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct V2ConnectionState {
    pub value: bool,
}

#[derive(Deserialize, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct ZoneStateApiResponse {
    pub setting: ZoneStateSettingApiResponse,
    pub activityDataPoints: ZoneStateActivityDataPointsApiResponse,
    pub sensorDataPoints: ZoneStateSensorDataPointsApiResponse,
    pub openWindow: Option<ZoneStateOpenWindowApiResponse>,
    #[serde(default)]
    pub link: Option<ZoneStateLinkApiResponse>,
    #[serde(default)]
    pub overlayType: Option<String>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
pub struct ZoneStateLinkApiResponse {
    pub state: String,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[allow(non_snake_case)]
pub struct ZoneStateOpenWindowApiResponse {
    pub detectedTime: String, // RFC 3339 timestamp
    pub durationInSeconds: i32,
    pub expiry: String,
    pub remainingTimeInSeconds: i32,
}

#[derive(Deserialize, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct ZoneStateSettingApiResponse {
    #[serde(rename = "type")]
    pub deviceType: String,
    pub power: Option<String>,
    pub temperature: Option<ZoneStateSettingTemperatureApiResponse>,
}

#[derive(Deserialize, Debug, PartialEq)]
pub struct ZoneStateSettingTemperatureApiResponse {
    pub celsius: f64,
    pub fahrenheit: f64,
}

#[derive(Deserialize, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct ZoneStateActivityDataPointsApiResponse {
    pub heatingPower: Option<ActivityDataPointsHeatingPowerApiResponse>,
    pub acPower: Option<ActivityDataPointsAcPowerApiResponse>,
}

#[derive(Deserialize, Debug, PartialEq)]
pub struct ActivityDataPointsHeatingPowerApiResponse {
    pub percentage: f64,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
pub struct ActivityDataPointsAcPowerApiResponse {
    pub value: String,
}

#[derive(Deserialize, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct ZoneStateSensorDataPointsApiResponse {
    pub insideTemperature: Option<SensorDataPointsInsideTemperatureApiResponse>,
    pub humidity: Option<SensorDataPointsHumidityApiResponse>,
}

#[derive(Deserialize, Debug, PartialEq)]
pub struct SensorDataPointsInsideTemperatureApiResponse {
    pub celsius: f64,
    pub fahrenheit: f64,
}

#[derive(Deserialize, Debug, PartialEq)]
pub struct SensorDataPointsHumidityApiResponse {
    pub percentage: f64,
}

#[derive(Deserialize, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct WeatherApiResponse {
    pub solarIntensity: WeatherSolarIntensityApiResponse,
    pub outsideTemperature: WeatherOutsideTemperatureApiResponse,
}

#[derive(Deserialize, Debug, PartialEq)]
pub struct WeatherSolarIntensityApiResponse {
    pub percentage: f64,
}

#[derive(Deserialize, Debug, PartialEq)]
pub struct WeatherOutsideTemperatureApiResponse {
    pub fahrenheit: f64,
    pub celsius: f64,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[allow(non_snake_case)]
pub struct HomeStateApiResponse {
    pub presence: String,
    #[serde(default)]
    pub presenceLocked: Option<bool>,
}

#[derive(Deserialize, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct AirComfortApiResponse {
    #[serde(default)]
    pub comfort: Vec<AirComfortRoomApiResponse>,
}

#[derive(Deserialize, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct AirComfortRoomApiResponse {
    pub roomId: i32,
    #[serde(default)]
    pub temperatureLevel: Option<String>,
    #[serde(default)]
    pub humidityLevel: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct AirComfortRoomMetric {
    pub zone: String,
    pub temperature_level: Option<f64>,
    pub humidity_level: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub struct DeviceMetric {
    pub zone: String,
    pub device_type: String,
    pub device: String,
    pub connected: Option<bool>,
    pub battery_low: Option<bool>,
    pub temperature_offset_celsius: Option<f64>,
}

pub struct ZoneStateResponse {
    pub name: String,
    pub state_response: ZoneStateApiResponse,
}

// --- Tado X (hops.tado.com) API models ---

#[derive(Deserialize, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct HopsRoomApiResponse {
    pub name: String,
    pub sensorDataPoints: HopsRoomSensorDataPoints,
    pub setting: HopsRoomSetting,
    pub heatingPower: Option<ActivityDataPointsHeatingPowerApiResponse>,
    pub connection: Option<HopsRoomConnection>,
    pub openWindow: Option<serde_json::Value>,
    pub manualControlTermination: Option<serde_json::Value>,
}

#[derive(Deserialize, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct HopsRoomSensorDataPoints {
    pub insideTemperature: Option<HopsTemperatureValue>,
    pub humidity: Option<SensorDataPointsHumidityApiResponse>,
}

#[derive(Deserialize, Debug, PartialEq)]
pub struct HopsTemperatureValue {
    pub value: f64,
}

#[derive(Deserialize, Debug, PartialEq)]
pub struct HopsRoomSetting {
    pub power: Option<String>,
    pub temperature: Option<HopsTemperatureValue>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
pub struct HopsRoomConnection {
    pub state: String,
}

#[derive(Deserialize, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct HopsRoomsAndDevicesApiResponse {
    #[serde(default)]
    pub rooms: Vec<HopsRoomDevicesEntry>,
    #[serde(default)]
    pub otherDevices: Vec<HopsDeviceApiResponse>,
}

#[derive(Deserialize, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct HopsRoomDevicesEntry {
    pub roomName: String,
    #[serde(default)]
    pub devices: Vec<HopsDeviceApiResponse>,
}

#[derive(Deserialize, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct HopsDeviceApiResponse {
    #[serde(rename = "type")]
    pub deviceType: String,
    #[serde(default)]
    pub serialNumber: Option<String>,
    #[serde(default)]
    pub connection: Option<HopsRoomConnection>,
    #[serde(default)]
    pub batteryState: Option<String>,
    #[serde(default)]
    pub temperatureOffset: Option<f64>,
}

fn celsius_to_fahrenheit(celsius: f64) -> f64 {
    ((celsius * 1.8 + 32.0) * 100.0).round() / 100.0
}

impl From<HopsRoomApiResponse> for ZoneStateResponse {
    fn from(room: HopsRoomApiResponse) -> Self {
        let setting_temp =
            room.setting
                .temperature
                .map(|t| ZoneStateSettingTemperatureApiResponse {
                    celsius: t.value,
                    fahrenheit: celsius_to_fahrenheit(t.value),
                });

        let inside_temp = room.sensorDataPoints.insideTemperature.map(|t| {
            SensorDataPointsInsideTemperatureApiResponse {
                celsius: t.value,
                fahrenheit: celsius_to_fahrenheit(t.value),
            }
        });

        let open_window = room.openWindow.map(|_| ZoneStateOpenWindowApiResponse {
            detectedTime: String::new(),
            durationInSeconds: 0,
            expiry: String::new(),
            remainingTimeInSeconds: 0,
        });

        let link = room.connection.map(|c| ZoneStateLinkApiResponse {
            state: if c.state == "CONNECTED" {
                "ONLINE".to_string()
            } else {
                c.state
            },
        });

        let overlay_type = room.manualControlTermination.map(|_| "MANUAL".to_string());

        ZoneStateResponse {
            name: room.name,
            state_response: ZoneStateApiResponse {
                setting: ZoneStateSettingApiResponse {
                    deviceType: "HEATING".to_string(),
                    power: room.setting.power,
                    temperature: setting_temp,
                },
                activityDataPoints: ZoneStateActivityDataPointsApiResponse {
                    heatingPower: room.heatingPower,
                    acPower: None,
                },
                sensorDataPoints: ZoneStateSensorDataPointsApiResponse {
                    insideTemperature: inside_temp,
                    humidity: room.sensorDataPoints.humidity,
                },
                openWindow: open_window,
                link,
                overlayType: overlay_type,
            },
        }
    }
}
