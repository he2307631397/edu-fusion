use std::process::ExitCode;

use vision_service::config::{load_development_dotenv, ServiceConfig};
use vision_service::server::run_server;

#[tokio::main]
async fn main() -> ExitCode {
    load_development_dotenv();

    let config = match ServiceConfig::from_process_args(std::env::args()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("vision-service: {error}");
            return ExitCode::from(2);
        }
    };

    if let Err(error) = config.validate_startup_secrets(|name| std::env::var(name)) {
        eprintln!("vision-service: {error}");
        return ExitCode::from(2);
    }

    println!("vision-service listening on http://{}", config.http.listen);

    match run_server(config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("vision-service: server error: {error}");
            ExitCode::FAILURE
        }
    }
}
