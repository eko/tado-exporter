#[macro_use]
extern crate prometheus;

mod config;
mod tado;

use env_logger::{Builder as LoggerBuilder, Env};
use hyper::{service::make_service_fn, service::service_fn, Server};
use log::{error, info, warn};
use std::convert::Infallible;
use std::time::Duration;

use config::loader as config_loader;
use tado::client::Client as TadoClient;
use tado::metrics;

#[tokio::main]
async fn main() {
    LoggerBuilder::from_env(Env::default().default_filter_or("info")).init();

    let config = config_loader::load();

    // start ticker
    run_ticker(config);

    // set up http server
    let addr = ([0, 0, 0, 0], 9898).into();
    info!("starting tado° exporter on address: {:?}", addr);

    let make_svc =
        make_service_fn(|_conn| async { Ok::<_, Infallible>(service_fn(metrics::renderer)) });

    let server = Server::bind(&addr).serve(make_svc);

    // start HTTP server
    if let Err(e) = server.await {
        error!("a server error occurred: {}", e);
    }
}

fn run_ticker(config: config_loader::Config) {
    tokio::spawn(async move {
        let mut tado_client = TadoClient::new(config.client_id).with_token_file(config.token_file);

        let mut retry_delay = Duration::from_secs(5);
        let max_retry_delay = Duration::from_secs(60);
        loop {
            match tado_client.authenticate().await {
                Ok(()) => break,
                Err(e) => {
                    warn!(
                        "unable to authenticate ({}); retrying in {}s...",
                        e,
                        retry_delay.as_secs()
                    );
                    tokio::time::sleep(retry_delay).await;
                    retry_delay = std::cmp::min(retry_delay * 2, max_retry_delay);
                }
            }
        }

        info!("waiting for the first tick in {} seconds...", config.ticker);

        // Use a ticker instead of sleeping within the loop.
        // This prevents drift as the ticker keeps counting down during refresh, unlike sleep.
        let mut ticker = tokio::time::interval(Duration::from_secs(config.ticker));
        ticker.tick().await;

        loop {
            ticker.tick().await;
            if let Err(e) = tado_client.refresh_authentication().await {
                error!("unable to refresh authentication tokens: {}", e);
                continue;
            }

            metrics::set_zones(tado_client.retrieve_zones().await);

            if config.collect.weather {
                metrics::set_weather(tado_client.retrieve_weather().await);
            }
            if config.collect.presence {
                metrics::set_home_state(tado_client.retrieve_home_state().await);
            }
            if config.collect.devices {
                metrics::set_devices(tado_client.retrieve_devices().await);
            }
            if config.collect.air_comfort {
                metrics::set_air_comfort(tado_client.retrieve_air_comfort().await);
            }
            if config.collect.ratelimit {
                metrics::set_ratelimit_remaining(tado_client.last_ratelimit_remaining());
            }
        }
    });
}
