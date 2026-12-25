//! The entry point: serves, issues central keys, or answers a health check.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::process::ExitCode;
use std::time::Duration;

use axum::extract::FromRef;
use serde_json::json;
use server_axum::app::app;
use server_axum::cli::CentralKeyCommand;
use server_axum::config::Config;
use server_axum::modules::auth::seed_demo_account;
use server_axum::modules::central::keys::ApiKeyService;
use server_axum::state::AppState;
use server_axum::util::logger::{LogLevel, Logger};
use server_axum::util::writable::{ensure_writable_directory, writable_directories};
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

const USAGE: &str = "Usage:
  server-axum                           run the server
  server-axum central-key <command>     manage the keys of the central plugin routes
  server-axum healthcheck               exit with 0 when the server on PORT answers";

/// A request that has not finished after this long is not going to.
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(10);

#[tokio::main]
async fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.first().map(String::as_str) {
        None => serve().await,
        Some("central-key") => match CentralKeyCommand::parse(&arguments[1..]) {
            Ok(command) => manage_central_keys(command).await,
            Err(reason) => return usage(&reason),
        },
        Some("healthcheck") => check_health().await,
        Some(_) => return usage(USAGE),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}

fn usage(reason: &str) -> ExitCode {
    eprintln!("{reason}");
    ExitCode::from(2)
}

async fn serve() -> Result<(), String> {
    let config = Config::from_env()?;
    // Before the first connection: a driver that cannot write names neither the path nor
    // the reason, which is almost always that this process is unprivileged.
    for (directory, what) in writable_directories(&config) {
        ensure_writable_directory(&directory, what)?;
    }
    let logger = Logger::new(config.log_level);
    let state = AppState::open(config, logger).await?;
    let (config, logger) = (&state.config, state.logger.clone());
    seed_demo_account(&state).await;
    if config.central_key.is_none() {
        logger.info("no master key: central plugin routes accept issued keys only", json!({}));
    }
    if config.leaves_database_tls_open() {
        logger.warn("the certificate of the remote database is not checked: set sslmode in DATABASE_URL", json!({}));
    }

    let listener = listen(config.port).await?;
    let details = json!({
        "port": config.port, "env": config.environment.name(), "database": config.database_provider.name(),
    });
    logger.info("server listening", details);

    let routes = app(state.clone()).into_make_service_with_connect_info::<SocketAddr>();
    let (stopping, mut stopped) = tokio::sync::watch::channel(false);
    let server = axum::serve(listener, routes).with_graceful_shutdown({
        let logger = logger.clone();
        async move {
            logger.info("shutting down", json!({ "signal": stop_signal().await }));
            let _ = stopping.send(true);
        }
    });
    let timeout = async {
        let _ = stopped.wait_for(|is_stopping| *is_stopping).await;
        tokio::time::sleep(SHUTDOWN_LIMIT).await;
    };
    tokio::select! {
        served = server => served.map_err(|error| error.to_string())?,
        () = timeout => {
            logger.error("shutdown timed out, exiting anyway", json!({}));
            // A blocked thread would keep the runtime from ending.
            std::process::exit(1);
        }
    }
    state.db.close().await;
    Ok(())
}

/// Listens on every address, also where the machine has no IPv6.
async fn listen(port: u16) -> Result<TcpListener, String> {
    match TcpListener::bind((Ipv6Addr::UNSPECIFIED, port)).await {
        Ok(listener) => Ok(listener),
        Err(_) => TcpListener::bind((Ipv4Addr::UNSPECIFIED, port))
            .await
            .map_err(|error| format!("Cannot listen on port {port}: {error}")),
    }
}

async fn stop_signal() -> &'static str {
    let (Ok(mut terminate), Ok(mut interrupt)) = (signal(SignalKind::terminate()), signal(SignalKind::interrupt()))
    else {
        return std::future::pending().await;
    };
    tokio::select! {
        _ = terminate.recv() => "SIGTERM",
        _ = interrupt.recv() => "SIGINT",
    }
}

async fn manage_central_keys(command: CentralKeyCommand) -> Result<(), String> {
    let state = AppState::open(Config::from_env()?, Logger::new(LogLevel::Error)).await?;
    let result = command.run(&ApiKeyService::from_ref(&state)).await;
    state.db.close().await;
    for line in result? {
        println!("{line}");
    }
    Ok(())
}

/// What the container asks: whether the server beside it answers and reaches its database.
async fn check_health() -> Result<(), String> {
    let url = format!("http://127.0.0.1:{}/health/ready", Config::from_env()?.port);
    let client = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(5)).build();
    let request = client.map_err(|error| error.to_string())?.get(url).send();
    request.await.and_then(|response| response.error_for_status()).map(drop).map_err(|error| error.to_string())
}
