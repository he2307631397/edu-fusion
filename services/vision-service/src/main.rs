use std::process::ExitCode;

use vision_service::config::HttpConfig;
use vision_service::server::run_server;

#[tokio::main]
async fn main() -> ExitCode {
    let config = match HttpConfig::from_args(std::env::args()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("vision-service: {error}");
            return ExitCode::from(2);
        }
    };

    println!("vision-service listening on http://{}", config.listen);

    match run_server(config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("vision-service: server error: {error}");
            ExitCode::FAILURE
        }
    }
}
