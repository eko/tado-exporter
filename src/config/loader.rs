use std::env;

pub struct Config {
    pub ticker: u64,
    pub client_id: String,
    pub token_file: Option<String>,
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
        println!("------------------------------------");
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
        env::remove_var("EXPORTER_TICKER");
        env::remove_var("EXPORTER_CLIENT_ID");
        env::remove_var("EXPORTER_TOKEN_FILE");

        // when
        let config = load();

        // then we should load default values
        assert_eq!(config.ticker, 10);
        assert_eq!(config.client_id, "1bb50063-6b0c-4d11-bd99-387f4a91cc46");
        assert_eq!(config.token_file, None);

        // given the following environment variable values
        env::set_var("EXPORTER_TICKER", "30");
        env::set_var("EXPORTER_CLIENT_ID", "client-123");
        env::set_var("EXPORTER_TOKEN_FILE", "/tmp/tado-tokens.json");

        // when
        let config = load();

        // then we should have these values set
        assert_eq!(config.ticker, 30);
        assert_eq!(config.client_id, "client-123");
        assert_eq!(config.token_file.as_deref(), Some("/tmp/tado-tokens.json"));

        env::remove_var("EXPORTER_TICKER");
        env::remove_var("EXPORTER_CLIENT_ID");
        env::remove_var("EXPORTER_TOKEN_FILE");
    }
}
