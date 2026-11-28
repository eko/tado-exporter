use std::env;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectConfig {
    pub weather: bool,
    pub presence: bool,
    pub devices: bool,
    pub air_comfort: bool,
    pub ratelimit: bool,
}

pub struct Config {
    pub ticker: u64,
    pub client_id: String,
    pub token_file: Option<String>,
    pub collect: CollectConfig,
}

impl Config {
    pub fn print(&self) {
        println!("--- tado° exporter configuration ---");
        println!("Ticker seconds: {}", self.ticker);
        println!("Client ID: {}", self.client_id);
        match &self.token_file {
            Some(path) => println!("Token file: {}", path),
            None => println!("Token file: <none (in-memory)>"),
        }
        println!(
            "Collectors: weather={}, presence={}, devices={}, air_comfort={}, ratelimit={}",
            self.collect.weather,
            self.collect.presence,
            self.collect.devices,
            self.collect.air_comfort,
            self.collect.ratelimit,
        );
        println!("------------------------------------");
    }
}

fn parse_bool_env(key: &str, default: bool) -> bool {
    match env::var(key) {
        Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => true,
            "0" | "false" | "no" | "off" => false,
            _ => default,
        },
        Err(_) => default,
    }
}

pub fn load() -> Config {
    let config = Config {
        ticker: match env::var("EXPORTER_TICKER") {
            Ok(v) => v.parse::<u64>().unwrap(),
            Err(_) => 10,
        },
        client_id: match env::var("EXPORTER_CLIENT_ID") {
            Ok(v) => v,
            Err(_) => "1bb50063-6b0c-4d11-bd99-387f4a91cc46".to_string(),
        },
        token_file: env::var("EXPORTER_TOKEN_FILE")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty()),
        collect: CollectConfig {
            weather: parse_bool_env("EXPORTER_COLLECT_WEATHER", true),
            presence: parse_bool_env("EXPORTER_COLLECT_PRESENCE", false),
            devices: parse_bool_env("EXPORTER_COLLECT_DEVICES", false),
            air_comfort: parse_bool_env("EXPORTER_COLLECT_AIR_COMFORT", false),
            ratelimit: parse_bool_env("EXPORTER_COLLECT_RATELIMIT", false),
        },
    };

    config.print();

    config
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_load() {
        // Given no env variable are set
        for key in [
            "EXPORTER_TICKER",
            "EXPORTER_CLIENT_ID",
            "EXPORTER_TOKEN_FILE",
            "EXPORTER_COLLECT_WEATHER",
            "EXPORTER_COLLECT_PRESENCE",
            "EXPORTER_COLLECT_DEVICES",
            "EXPORTER_COLLECT_AIR_COMFORT",
            "EXPORTER_COLLECT_RATELIMIT",
        ] {
            env::remove_var(key);
        }

        // when
        let config = load();

        // then we should load default values
        assert_eq!(config.ticker, 10);
        assert_eq!(config.client_id, "1bb50063-6b0c-4d11-bd99-387f4a91cc46");
        assert_eq!(config.token_file, None);
        assert_eq!(
            config.collect,
            CollectConfig {
                weather: true,
                presence: false,
                devices: false,
                air_comfort: false,
                ratelimit: false,
            }
        );

        // given the following environment variable values
        env::set_var("EXPORTER_TICKER", "30");
        env::set_var("EXPORTER_CLIENT_ID", "client-123");
        env::set_var("EXPORTER_TOKEN_FILE", "/tmp/tado-tokens.json");
        env::set_var("EXPORTER_COLLECT_WEATHER", "false");
        env::set_var("EXPORTER_COLLECT_PRESENCE", "true");
        env::set_var("EXPORTER_COLLECT_DEVICES", "1");
        env::set_var("EXPORTER_COLLECT_AIR_COMFORT", "yes");
        env::set_var("EXPORTER_COLLECT_RATELIMIT", "on");

        // when
        let config = load();

        // then we should have these values set
        assert_eq!(config.ticker, 30);
        assert_eq!(config.client_id, "client-123");
        assert_eq!(config.token_file.as_deref(), Some("/tmp/tado-tokens.json"));
        assert_eq!(
            config.collect,
            CollectConfig {
                weather: false,
                presence: true,
                devices: true,
                air_comfort: true,
                ratelimit: true,
            }
        );

        for key in [
            "EXPORTER_TICKER",
            "EXPORTER_CLIENT_ID",
            "EXPORTER_TOKEN_FILE",
            "EXPORTER_COLLECT_WEATHER",
            "EXPORTER_COLLECT_PRESENCE",
            "EXPORTER_COLLECT_DEVICES",
            "EXPORTER_COLLECT_AIR_COMFORT",
            "EXPORTER_COLLECT_RATELIMIT",
        ] {
            env::remove_var(key);
        }
    }
}
