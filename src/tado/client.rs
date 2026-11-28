use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::vec::Vec;

use lazy_static::lazy_static;
use log::{error, info, warn};
use reqwest;

use super::error::AuthError;
use super::model::{
    AuthStartResponse, AuthTokensErrorResponse, AuthTokensResponse, HomeGeneration,
    HomeInfoApiResponse, HopsRoomApiResponse, MeApiResponse, WeatherApiResponse,
    ZoneStateApiResponse, ZoneStateResponse, ZonesApiResponse,
};

const AUTH_PENDING_MESSAGE: &str = "authorization_pending";

lazy_static! {
    static ref AUTH_START_URL: reqwest::Url = "https://login.tado.com/oauth2/device_authorize"
        .parse()
        .unwrap();
    static ref AUTH_TOKEN_URL: reqwest::Url =
        "https://login.tado.com/oauth2/token".parse().unwrap();
    pub static ref BASE_URL: reqwest::Url = "https://my.tado.com/api/v2/".parse().unwrap();
    pub static ref HOPS_URL: reqwest::Url = "https://hops.tado.com/".parse().unwrap();
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Open a file for writing that only its owner can read, as it holds API credentials.
fn open_private(path: &std::path::Path) -> std::io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Applied on creation, so the file is never readable by others, even briefly.
        options.mode(0o600);
    }
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        // Also tighten a file that already existed with wider permissions.
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
}

pub struct Client {
    http_client: reqwest::Client,
    base_url: reqwest::Url,
    hops_url: reqwest::Url,
    auth_start_url: reqwest::Url,
    auth_token_url: reqwest::Url,

    // API Authentication information.
    client_id: String,
    token_file: Option<PathBuf>,
    tokens: AuthTokensResponse,
    tokens_refresh_by: Instant,

    home_id: i32,
    home_generation: Option<HomeGeneration>,
}

impl Client {
    pub fn new(client_id: String) -> Client {
        Client::with_base_urls(BASE_URL.clone(), HOPS_URL.clone(), client_id)
    }

    pub fn with_token_file(mut self, token_file: Option<String>) -> Self {
        self.token_file = token_file.map(PathBuf::from);
        self
    }

    #[cfg(test)]
    fn with_base_url(base_url: reqwest::Url, client_id: String) -> Client {
        Client::with_base_urls(base_url, HOPS_URL.clone(), client_id)
    }

    fn with_base_urls(base_url: reqwest::Url, hops_url: reqwest::Url, client_id: String) -> Client {
        Client {
            http_client: reqwest::Client::new(),
            base_url,
            hops_url,
            auth_start_url: AUTH_START_URL.clone(),
            auth_token_url: AUTH_TOKEN_URL.clone(),
            client_id,
            token_file: None,
            tokens: AuthTokensResponse {
                access_token: String::default(),
                expires_in: 0,
                refresh_token: String::default(),
                expires_at: None,
            },
            tokens_refresh_by: Instant::now(),
            home_id: 0,
            home_generation: None,
        }
    }

    #[cfg(test)]
    fn with_auth_urls(
        mut self,
        auth_start_url: reqwest::Url,
        auth_token_url: reqwest::Url,
    ) -> Self {
        self.auth_start_url = auth_start_url;
        self.auth_token_url = auth_token_url;
        self
    }

    /// Authenticate to the Tado API service.
    ///
    /// The authentication processes uses the oauth2 device code grant flow as required by Tado
    /// <https://support.tado.com/en/articles/8565472-how-do-i-authenticate-to-access-the-rest-api>.
    /// The user has to approve the login by visiting the URL written to the logs.
    ///
    /// If `token_file` is configured and contains valid tokens, they are reused (and refreshed
    /// if needed) before falling back to the device code grant flow.
    pub async fn authenticate(&mut self) -> Result<(), AuthError> {
        if self.load_tokens() {
            match self.refresh_authentication().await {
                Ok(()) => {
                    info!("Authenticated using persisted tokens");
                    return Ok(());
                }
                Err(e) => {
                    warn!(
                        "Persisted tokens could not be refreshed ({}); falling back to device auth flow",
                        e
                    );
                }
            }
        }

        // Start device authentication flow.
        let start_params = [
            ("client_id", self.client_id.as_str()),
            ("scope", "offline_access"),
        ];
        let resp = self
            .http_client
            .post(self.auth_start_url.clone())
            .form(&start_params)
            .send()
            .await?
            .error_for_status()?;
        let start = resp.json::<AuthStartResponse>().await?;
        info!(
            "Started device authentication flow with URL {}",
            start.verification_uri_complete
        );

        // Wait for API tokens to be returned once the flow is complete.
        self.wait_for_tokens(start).await?;
        Ok(())
    }

    /// Load persisted tokens, if any. Any problem with the file only falls back to the
    /// device code grant flow, so that the exporter never gets stuck on it.
    fn load_tokens(&mut self) -> bool {
        let path = match &self.token_file {
            Some(p) if p.exists() => p.clone(),
            _ => return false,
        };

        let contents = match fs::read_to_string(&path) {
            Ok(contents) => contents,
            Err(e) => {
                warn!(
                    "Unable to read persisted tokens from {}: {}",
                    path.display(),
                    e
                );
                return false;
            }
        };
        if contents.trim().is_empty() {
            return false;
        }

        match serde_json::from_str::<AuthTokensResponse>(&contents) {
            Ok(tokens) => {
                if tokens.access_token.is_empty() && tokens.refresh_token.is_empty() {
                    return false;
                }
                let now = now_unix_secs();
                let remaining = tokens
                    .expires_at
                    .map(|exp| exp.saturating_sub(now).saturating_sub(10))
                    .unwrap_or(0);
                self.tokens = tokens;
                self.tokens_refresh_by = Instant::now() + Duration::from_secs(remaining);
                info!("Loaded persisted tokens from {}", path.display());
                true
            }
            Err(e) => {
                warn!(
                    "Unable to parse persisted tokens from {}: {}",
                    path.display(),
                    e
                );
                false
            }
        }
    }

    fn save_tokens(&self) {
        let path = match &self.token_file {
            Some(p) => p,
            None => return,
        };

        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                if let Err(e) = fs::create_dir_all(parent) {
                    warn!("Unable to create token file parent directory: {}", e);
                }
            }
        }

        let payload = match serde_json::to_string_pretty(&self.tokens) {
            Ok(s) => s,
            Err(e) => {
                error!("Unable to serialize tokens: {}", e);
                return;
            }
        };

        // Prefer atomic temp file + rename, with safe in-place fallback for Docker file bind mounts.
        let tmp_path = path.with_extension("json.tmp");
        let write_atomic = (|| -> std::io::Result<()> {
            let mut file = open_private(&tmp_path)?;
            file.write_all(payload.as_bytes())?;
            file.sync_all()?;
            fs::rename(&tmp_path, path)?;
            Ok(())
        })();

        if let Err(atomic_err) = write_atomic {
            let _ = fs::remove_file(&tmp_path);
            let write_inplace = (|| -> std::io::Result<()> {
                let mut file = open_private(path)?;
                file.write_all(payload.as_bytes())?;
                file.sync_all()?;
                Ok(())
            })();

            if let Err(inplace_err) = write_inplace {
                error!(
                    "Unable to persist tokens to {} (atomic: {}, inplace: {})",
                    path.display(),
                    atomic_err,
                    inplace_err
                );
            }
        }
    }

    async fn get(&self, url: reqwest::Url) -> Result<reqwest::Response, reqwest::Error> {
        let resp = self
            .http_client
            .get(url)
            .header(
                "Authorization",
                format!("Bearer {}", self.tokens.access_token),
            )
            .send()
            .await?;

        if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            let rl = resp
                .headers()
                .get("ratelimit")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("unknown");
            warn!(
                "Tado API rate limit reached (HTTP 429) on {} (ratelimit: {})",
                resp.url().path(),
                rl
            );
        }

        resp.error_for_status()
    }

    async fn me(&self) -> Result<MeApiResponse, reqwest::Error> {
        let url = self.base_url.join("/api/v2/me").unwrap();
        let resp = self.get(url).await?;

        resp.json::<MeApiResponse>().await
    }

    async fn home_info(&self) -> Result<HomeInfoApiResponse, reqwest::Error> {
        let endpoint = format!("/api/v2/homes/{}", self.home_id);
        let url = self.base_url.join(&endpoint).unwrap();
        let resp = self.get(url).await?;

        resp.json::<HomeInfoApiResponse>().await
    }

    async fn zones(&mut self) -> Result<Vec<ZonesApiResponse>, reqwest::Error> {
        let endpoint = format!("/api/v2/homes/{}/zones", self.home_id);
        let url = self.base_url.join(&endpoint).unwrap();

        let resp = self.get(url).await?;

        resp.json::<Vec<ZonesApiResponse>>().await
    }

    async fn zone_state(&mut self, zone_id: i32) -> Result<ZoneStateApiResponse, reqwest::Error> {
        let endpoint = format!("/api/v2/homes/{}/zones/{}/state", self.home_id, zone_id);
        let url = self.base_url.join(&endpoint).unwrap();

        let resp = self.get(url).await?;

        resp.json::<ZoneStateApiResponse>().await
    }

    async fn hops_rooms(&self) -> Result<Vec<HopsRoomApiResponse>, reqwest::Error> {
        let endpoint = format!("homes/{}/rooms", self.home_id);
        let url = self.hops_url.join(&endpoint).unwrap();

        let resp = self.get(url).await?;

        resp.json::<Vec<HopsRoomApiResponse>>().await
    }

    async fn weather(&self) -> Result<WeatherApiResponse, reqwest::Error> {
        let endpoint = format!("homes/{}/weather/", self.home_id);
        let url = self.base_url.join(&endpoint).unwrap();

        let resp = self.get(url).await?;

        resp.json::<WeatherApiResponse>().await
    }

    async fn ensure_home_discovered(&mut self) -> bool {
        if self.home_id == 0 {
            let me_response = match self.me().await {
                Ok(resp) => resp,
                Err(e) => {
                    error!("unable to retrieve home identifier: {}", e);
                    return false;
                }
            };

            match me_response.homes.first() {
                Some(home) => self.home_id = home.id,
                None => {
                    error!("no homes found in Tado account");
                    return false;
                }
            }
        }

        // The generation is only cached once it is known: on a transient error,
        // guessing would keep a tado° X home on the wrong API until a restart.
        if self.home_generation.is_none() {
            match self.home_info().await {
                Ok(info) => {
                    let generation = HomeGeneration::from_api(info.generation.as_deref());
                    info!("detected Tado home generation: {:?}", generation);
                    self.home_generation = Some(generation);
                }
                Err(e) => {
                    error!("unable to retrieve home generation: {}", e);
                    return false;
                }
            }
        }

        true
    }

    /// Refresh the API access token if it expired.
    pub async fn refresh_authentication(&mut self) -> Result<(), AuthError> {
        if Instant::now() < self.tokens_refresh_by {
            return Ok(());
        }

        let refresh_params = [
            ("client_id", self.client_id.as_str()),
            ("grant_type", "refresh_token"),
            ("refresh_token", self.tokens.refresh_token.as_str()),
        ];
        let resp = self
            .http_client
            .post(self.auth_token_url.clone())
            .form(&refresh_params)
            .send()
            .await?
            .error_for_status()?;

        let tokens = resp.json::<AuthTokensResponse>().await?;
        self.set_tokens(tokens);
        info!("API access tokens refreshed");
        Ok(())
    }

    pub async fn retrieve_zones(&mut self) -> Vec<ZoneStateResponse> {
        if !self.ensure_home_discovered().await {
            return Vec::new();
        }

        if self.home_generation == Some(HomeGeneration::LineX) {
            return match self.hops_rooms().await {
                Ok(rooms) => rooms.into_iter().map(ZoneStateResponse::from).collect(),
                Err(e) => {
                    error!("unable to retrieve Tado X rooms: {}", e);
                    Vec::new()
                }
            };
        }

        // V3 / V3+ (PreLineX) flow: retrieve home different zones
        let zones_response = match self.zones().await {
            Ok(resp) => resp,
            Err(e) => {
                error!("unable to retrieve home zones: {}", e);
                return Vec::new();
            }
        };

        let mut response = Vec::<ZoneStateResponse>::new();

        for zone in zones_response {
            info!("retrieving zone details for {}...", zone.name);
            let zone_state_response = match self.zone_state(zone.id).await {
                Ok(resp) => resp,
                Err(e) => {
                    error!("unable to retrieve home zone '{}' state: {}", zone.name, e);
                    return Vec::new();
                }
            };

            response.push(ZoneStateResponse {
                name: zone.name,
                state_response: zone_state_response,
            });
        }

        response
    }

    pub async fn retrieve_weather(&mut self) -> Option<WeatherApiResponse> {
        info!("retrieving weather details ...");

        if !self.ensure_home_discovered().await {
            return None;
        }

        // retrieve weather state
        let weather_response = match self.weather().await {
            Ok(resp) => resp,
            Err(e) => {
                error!("unable to retrieve weather info: {}", e);
                return None;
            }
        };

        Some(weather_response)
    }

    /// Set the API access tokens to use, manage related metadata and persist them if configured.
    fn set_tokens(&mut self, mut tokens: AuthTokensResponse) {
        // Reduce the tokens validity slightly to refresh before they expire.
        let expires_in = tokens.expires_in.saturating_sub(10);
        tokens.expires_at = Some(now_unix_secs() + tokens.expires_in);
        self.tokens = tokens;
        self.tokens_refresh_by = Instant::now() + Duration::from_secs(expires_in);
        self.save_tokens();
    }

    async fn wait_for_tokens(&mut self, start: AuthStartResponse) -> Result<(), AuthError> {
        let must_complete_by = Instant::now() + Duration::from_secs(start.expires_in);
        let token_params = [
            ("client_id", self.client_id.as_str()),
            ("device_code", &start.device_code),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ];
        while Instant::now() < must_complete_by {
            let resp = self
                .http_client
                .post(self.auth_token_url.clone())
                .form(&token_params)
                .send()
                .await?;
            match resp.status() {
                reqwest::StatusCode::OK => {
                    let tokens = resp.json::<AuthTokensResponse>().await?;
                    self.set_tokens(tokens);
                    info!("Device authentication flow completed");
                    return Ok(());
                }
                reqwest::StatusCode::BAD_REQUEST => {
                    let error = resp
                        .error_for_status_ref()
                        .expect_err("must be error for BAD_REQUEST");
                    let failure = resp.json::<AuthTokensErrorResponse>().await?;
                    if failure.error != AUTH_PENDING_MESSAGE {
                        return Err(AuthError::from(error));
                    }
                }
                _ => {
                    let status = resp.status();
                    let url = resp.url().clone();
                    resp.error_for_status()?;
                    return Err(AuthError::UnexpectedStatus(status, url));
                }
            }
            info!("Device authentication flow still pending, will retry");
            tokio::time::sleep(Duration::from_secs(start.interval)).await;
        }
        Err(AuthError::Timeout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tado::model::{
        ActivityDataPointsHeatingPowerApiResponse, SensorDataPointsHumidityApiResponse,
        SensorDataPointsInsideTemperatureApiResponse, WeatherOutsideTemperatureApiResponse,
        WeatherSolarIntensityApiResponse, ZoneStateActivityDataPointsApiResponse,
        ZoneStateApiResponse, ZoneStateLinkApiResponse, ZoneStateOpenWindowApiResponse,
        ZoneStateSensorDataPointsApiResponse, ZoneStateSettingApiResponse,
        ZoneStateSettingTemperatureApiResponse,
    };

    use rstest::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn test_new() {
        let client = Client::new("client_id".to_string());

        assert_eq!(client.client_id, "client_id");
        assert_eq!(client.base_url, *BASE_URL);
    }

    #[test]
    fn test_with_base_url() {
        let client = Client::with_base_url(
            "https://example.com".parse().unwrap(),
            "client_id".to_string(),
        );

        assert_eq!(client.client_id, "client_id");
        assert_eq!(client.base_url, "https://example.com".parse().unwrap());
    }

    #[rstest(response_str, expected,
        case(
            r#"
            {
                "solarIntensity": {
                  "type": "PERCENTAGE",
                  "percentage": 18.3,
                  "timestamp": "2022-09-03T17:43:41.088Z"
                },
                "outsideTemperature": {
                  "celsius": 21.53,
                  "fahrenheit": 70.75,
                  "timestamp": "2022-09-03T17:43:41.088Z",
                  "type": "TEMPERATURE",
                  "precision": { "celsius": 0.01, "fahrenheit": 0.01 }
                },
                "weatherState": {
                  "type": "WEATHER_STATE",
                  "value": "CLOUDY_PARTLY",
                  "timestamp": "2022-09-03T17:43:41.088Z"
                }
              }
            "#,
            WeatherApiResponse {
                solarIntensity: WeatherSolarIntensityApiResponse {
                    percentage: 18.3,
                },
                outsideTemperature: WeatherOutsideTemperatureApiResponse{
                    celsius: 21.53,
                    fahrenheit: 70.75
                },
            }
        )
    )]
    #[actix_rt::test]
    async fn test_weather(response_str: &str, expected: WeatherApiResponse) {
        /*
        GIVEN an OSM client
        WHEN calling the capabilities() function
        THEN returns the sets of capablities and policies
        */

        // GIVEN
        let mock_server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("homes/0/weather/"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(response_str, "application/json"))
            .mount(&mock_server)
            .await;

        let client =
            Client::with_base_url(mock_server.uri().parse().unwrap(), "client_id".to_string());

        // WHEN
        let actual = client.weather().await.unwrap();

        // THEN
        assert_eq!(actual, expected);
    }

    #[rstest(response_str, expected,
        case(
            r#"{
                "setting":{
                  "type":"tado",
                  "temperature":{
                    "celsius":21.53,
                    "fahrenheit":70.75
                  }
                },
                "activityDataPoints":{
                  "heatingPower":{
                    "percentage":0.0
                  },
                  "acPower":null
                },
                "sensorDataPoints":{
                  "insideTemperature":{
                    "celsius":25.0,
                    "fahrenheit":77.0
                  },
                  "humidity":{
                    "percentage":75.0
                  }
                }
              }"#,
            ZoneStateApiResponse {
                setting : ZoneStateSettingApiResponse {
                    deviceType: "tado".to_string(),
                    power: None,
                    temperature: Some(ZoneStateSettingTemperatureApiResponse {
                        celsius: 21.53,
                        fahrenheit: 70.75
                    })
                },
                activityDataPoints : ZoneStateActivityDataPointsApiResponse {
                    heatingPower : Some(ActivityDataPointsHeatingPowerApiResponse {
                        percentage: 0.0
                    }),
                    acPower : None
                },
                openWindow: None,
                link: None,
                overlayType: None,
                sensorDataPoints: ZoneStateSensorDataPointsApiResponse {
                    insideTemperature : Some(SensorDataPointsInsideTemperatureApiResponse {
                        celsius: 25.0,
                        fahrenheit: 77.0
                    }),
                    humidity : Some(SensorDataPointsHumidityApiResponse {
                        percentage: 75.0
                    })
                }
            }
        ),
        case(
            r#"{
                "setting":{
                  "type":"tado",
                  "temperature":{
                    "celsius":21.53,
                    "fahrenheit":70.75
                  }
                },
                "openWindow":{
                    "detectedTime":"2022-11-21T11:15:32Z",
                    "durationInSeconds":900,
                    "expiry":"2022-11-21T11:30:32Z",
                    "remainingTimeInSeconds":662
                },
                "link":{"state":"ONLINE"},
                "overlayType":"MANUAL",
                "activityDataPoints":{
                  "heatingPower":{
                    "percentage":0.0
                  },
                  "acPower":null
                },
                "sensorDataPoints":{
                  "insideTemperature":{
                    "celsius":25.0,
                    "fahrenheit":77.0
                  },
                  "humidity":{
                    "percentage":75.0
                  }
                }
              }"#,
            ZoneStateApiResponse {
                setting : ZoneStateSettingApiResponse {
                    deviceType: "tado".to_string(),
                    power: None,
                    temperature: Some(ZoneStateSettingTemperatureApiResponse {
                        celsius: 21.53,
                        fahrenheit: 70.75
                    })
                },
                openWindow : Some(ZoneStateOpenWindowApiResponse {
                    detectedTime: "2022-11-21T11:15:32Z".to_string(),
                    durationInSeconds: 900,
                    expiry: "2022-11-21T11:30:32Z".to_string(),
                    remainingTimeInSeconds: 662
                }),
                link: Some(ZoneStateLinkApiResponse {
                    state: "ONLINE".to_string()
                }),
                overlayType: Some("MANUAL".to_string()),
                activityDataPoints : ZoneStateActivityDataPointsApiResponse {
                    heatingPower : Some(ActivityDataPointsHeatingPowerApiResponse {
                        percentage: 0.0
                    }),
                    acPower : None
                },
                sensorDataPoints: ZoneStateSensorDataPointsApiResponse {
                    insideTemperature : Some(SensorDataPointsInsideTemperatureApiResponse {
                        celsius: 25.0,
                        fahrenheit: 77.0
                    }),
                    humidity : Some(SensorDataPointsHumidityApiResponse {
                        percentage: 75.0
                    })
                }
            }
        ),
        // A hot water zone has no sensor and no activity data, and it has no
        // temperature when it is turned off.
        case(
            r#"{
                "setting":{
                  "type":"HOT_WATER",
                  "power":"OFF",
                  "temperature":null
                },
                "activityDataPoints":{},
                "sensorDataPoints":{}
              }"#,
            ZoneStateApiResponse {
                setting : ZoneStateSettingApiResponse {
                    deviceType: "HOT_WATER".to_string(),
                    power: Some("OFF".to_string()),
                    temperature: None
                },
                activityDataPoints : ZoneStateActivityDataPointsApiResponse {
                    heatingPower : None,
                    acPower : None
                },
                openWindow: None,
                link: None,
                overlayType: None,
                sensorDataPoints: ZoneStateSensorDataPointsApiResponse {
                    insideTemperature : None,
                    humidity : None
                }
            }
        )
    )]
    #[actix_rt::test]
    async fn test_zone_state(response_str: &str, expected: ZoneStateApiResponse) {
        /*
        GIVEN an OSM client
        WHEN calling the zone_state() function
        THEN returns the zone state
        */

        // GIVEN
        let mock_server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("api/v2/homes/0/zones/0/state"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(response_str, "application/json"))
            .mount(&mock_server)
            .await;

        let mut client =
            Client::with_base_url(mock_server.uri().parse().unwrap(), "client_id".to_string());

        // WHEN
        let actual = client.zone_state(0).await.unwrap();

        // THEN
        assert_eq!(actual, expected);
    }

    #[actix_rt::test]
    async fn test_retrieve_zones_tado_x_line_x() {
        let mock_v2 = MockServer::start().await;
        let mock_hops = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/api/v2/me"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(r#"{"homes":[{"id":1001}]}"#, "application/json"),
            )
            .mount(&mock_v2)
            .await;

        Mock::given(method("GET"))
            .and(path("/api/v2/homes/1001"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(r#"{"id":1001,"generation":"LINE_X"}"#, "application/json"),
            )
            .mount(&mock_v2)
            .await;

        Mock::given(method("GET"))
            .and(path("/homes/1001/rooms"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"[
                    {
                        "id": 1,
                        "name": "Living Room",
                        "sensorDataPoints": {
                            "insideTemperature": {"value": 20.0},
                            "humidity": {"percentage": 55}
                        },
                        "setting": {"power": "ON", "temperature": {"value": 21.5}},
                        "heatingPower": {"percentage": 40},
                        "connection": {"state": "CONNECTED"},
                        "openWindow": null,
                        "manualControlTermination": {"type": "MANUAL"}
                    },
                    {
                        "id": 2,
                        "name": "Bedroom",
                        "sensorDataPoints": {
                            "insideTemperature": {"value": 18.0},
                            "humidity": {"percentage": 50}
                        },
                        "setting": {"power": "OFF", "temperature": null},
                        "heatingPower": {"percentage": 0},
                        "connection": {"state": "DISCONNECTED"},
                        "openWindow": {"remainingTimeInSeconds": 300},
                        "manualControlTermination": null
                    }
                ]"#,
                "application/json",
            ))
            .mount(&mock_hops)
            .await;

        let mut client = Client::with_base_urls(
            mock_v2.uri().parse().unwrap(),
            mock_hops.uri().parse().unwrap(),
            "client_id".to_string(),
        );

        let zones = client.retrieve_zones().await;
        assert_eq!(client.home_generation, Some(HomeGeneration::LineX));
        assert_eq!(zones.len(), 2);

        assert_eq!(zones[0].name, "Living Room");
        assert_eq!(zones[0].state_response.setting.deviceType, "HEATING");
        assert_eq!(zones[0].state_response.setting.power.as_deref(), Some("ON"));
        assert_eq!(
            zones[0].state_response.setting.temperature,
            Some(ZoneStateSettingTemperatureApiResponse {
                celsius: 21.5,
                fahrenheit: 70.7
            })
        );
        assert_eq!(
            zones[0].state_response.sensorDataPoints.insideTemperature,
            Some(SensorDataPointsInsideTemperatureApiResponse {
                celsius: 20.0,
                fahrenheit: 68.0
            })
        );
        assert_eq!(
            zones[0].state_response.link,
            Some(ZoneStateLinkApiResponse {
                state: "ONLINE".to_string()
            })
        );
        assert_eq!(
            zones[0].state_response.overlayType.as_deref(),
            Some("MANUAL")
        );
        assert!(zones[0].state_response.openWindow.is_none());

        assert_eq!(zones[1].name, "Bedroom");
        assert_eq!(
            zones[1].state_response.setting.power.as_deref(),
            Some("OFF")
        );
        assert!(zones[1].state_response.setting.temperature.is_none());
        assert!(zones[1].state_response.openWindow.is_some());
        assert!(zones[1].state_response.overlayType.is_none());
        assert_eq!(
            zones[1].state_response.link,
            Some(ZoneStateLinkApiResponse {
                state: "DISCONNECTED".to_string()
            })
        );
    }

    #[actix_rt::test]
    async fn test_retrieve_zones_v3_pre_line_x() {
        let mock_v2 = MockServer::start().await;
        let mock_hops = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/api/v2/me"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(r#"{"homes":[{"id":2002}]}"#, "application/json"),
            )
            .mount(&mock_v2)
            .await;

        Mock::given(method("GET"))
            .and(path("/api/v2/homes/2002"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"id":2002,"generation":"PRE_LINE_X"}"#,
                "application/json",
            ))
            .mount(&mock_v2)
            .await;

        Mock::given(method("GET"))
            .and(path("/api/v2/homes/2002/zones"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(r#"[{"id":1,"name":"Hall"}]"#, "application/json"),
            )
            .mount(&mock_v2)
            .await;

        Mock::given(method("GET"))
            .and(path("/api/v2/homes/2002/zones/1/state"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{
                    "setting":{"type":"HEATING","power":"ON","temperature":{"celsius":20.0,"fahrenheit":68.0}},
                    "link":{"state":"ONLINE"},
                    "overlayType":null,
                    "activityDataPoints":{"heatingPower":{"percentage":25.0}},
                    "sensorDataPoints":{"insideTemperature":{"celsius":19.5,"fahrenheit":67.1},"humidity":{"percentage":50.0}}
                }"#,
                "application/json",
            ))
            .mount(&mock_v2)
            .await;

        let mut client = Client::with_base_urls(
            mock_v2.uri().parse().unwrap(),
            mock_hops.uri().parse().unwrap(),
            "client_id".to_string(),
        );

        let zones = client.retrieve_zones().await;
        assert_eq!(client.home_generation, Some(HomeGeneration::PreLineX));
        assert_eq!(zones.len(), 1);
        assert_eq!(zones[0].name, "Hall");
        assert_eq!(zones[0].state_response.setting.deviceType, "HEATING");
    }

    #[actix_rt::test]
    async fn test_token_persistence_reload_and_refresh() {
        let mock_auth = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/oauth2/token"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"access_token":"new-access","expires_in":600,"refresh_token":"new-refresh"}"#,
                "application/json",
            ))
            .mount(&mock_auth)
            .await;

        let token_path =
            std::env::temp_dir().join(format!("tado_test_tokens_{}.json", std::process::id()));
        let _ = fs::remove_file(&token_path);

        // Write an expired persisted token (no expires_at -> forces refresh)
        fs::write(
            &token_path,
            r#"{"access_token":"old-access","expires_in":600,"refresh_token":"old-refresh"}"#,
        )
        .unwrap();

        let auth_start = format!("{}/oauth2/device_authorize", mock_auth.uri())
            .parse()
            .unwrap();
        let auth_token = format!("{}/oauth2/token", mock_auth.uri()).parse().unwrap();

        let mut client =
            Client::with_base_url(mock_auth.uri().parse().unwrap(), "test-client".to_string())
                .with_token_file(Some(token_path.to_string_lossy().to_string()))
                .with_auth_urls(auth_start, auth_token);

        client.authenticate().await.unwrap();
        assert_eq!(client.tokens.access_token, "new-access");
        assert_eq!(client.tokens.refresh_token, "new-refresh");
        assert!(client.tokens.expires_at.is_some());

        // Verify persisted content and 0600 permissions on Unix
        let saved = fs::read_to_string(&token_path).unwrap();
        assert!(saved.contains("new-refresh"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&token_path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        // Verify redacted Debug does not expose tokens
        let dbg = format!("{:?}", client.tokens);
        assert!(!dbg.contains("new-access"));
        assert!(!dbg.contains("new-refresh"));

        let _ = fs::remove_file(&token_path);
    }

    #[actix_rt::test]
    async fn test_rate_limit_429_handled_cleanly() {
        let mock_v2 = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/api/v2/me"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("ratelimit", "\"perday\";r=0;t=3600")
                    .set_body_string(""),
            )
            .mount(&mock_v2)
            .await;

        let mut client =
            Client::with_base_url(mock_v2.uri().parse().unwrap(), "client_id".to_string());

        let zones = client.retrieve_zones().await;
        assert!(zones.is_empty());
    }

    #[actix_rt::test]
    async fn test_home_generation_not_cached_on_error() {
        let mock_v2 = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/api/v2/me"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(r#"{"homes":[{"id":3003}]}"#, "application/json"),
            )
            .mount(&mock_v2)
            .await;

        Mock::given(method("GET"))
            .and(path("/api/v2/homes/3003"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&mock_v2)
            .await;

        let mut client =
            Client::with_base_url(mock_v2.uri().parse().unwrap(), "client_id".to_string());

        // A transient error must not lock the home into a guessed generation.
        assert!(client.retrieve_zones().await.is_empty());
        assert_eq!(client.home_generation, None);
    }

    #[actix_rt::test]
    async fn test_unusable_token_file_falls_back_to_device_flow() {
        let mock_auth = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/oauth2/device_authorize"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&mock_auth)
            .await;

        // A directory cannot be read as a token file.
        let token_path = std::env::temp_dir();

        let auth_start = format!("{}/oauth2/device_authorize", mock_auth.uri())
            .parse()
            .unwrap();
        let auth_token = format!("{}/oauth2/token", mock_auth.uri()).parse().unwrap();

        let mut client =
            Client::with_base_url(mock_auth.uri().parse().unwrap(), "test-client".to_string())
                .with_token_file(Some(token_path.to_string_lossy().to_string()))
                .with_auth_urls(auth_start, auth_token);

        // The device code grant flow is attempted instead of failing on the file.
        assert!(!client.load_tokens());
        assert!(client.authenticate().await.is_err());
        assert_eq!(mock_auth.received_requests().await.unwrap().len(), 1);
    }
}
