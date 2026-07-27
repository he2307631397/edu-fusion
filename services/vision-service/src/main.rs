use std::process::ExitCode;

use vision_service::config::{load_development_dotenv, ServiceConfig};
use vision_service::server::run_server;

#[tokio::main]
async fn main() -> ExitCode {
    init_logging();
    load_development_dotenv();

    tracing::info!("vision-service startup begin");
    let config = match ServiceConfig::from_process_args(std::env::args()) {
        Ok(config) => config,
        Err(error) => {
            tracing::error!(error = %error, "failed to load vision-service config");
            return ExitCode::from(2);
        }
    };

    if let Err(error) = config.validate_startup_secrets(|name| std::env::var(name)) {
        tracing::error!(error = %error, "vision-service startup secret validation failed");
        return ExitCode::from(2);
    }

    match run_server(config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error = %error, "vision-service server error");
            ExitCode::FAILURE
        }
    }
}

fn init_logging() {
    use tracing_subscriber::EnvFilter;

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("vision_service=info,ocr_runtime=info,tower_http=info"));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .try_init();
}
