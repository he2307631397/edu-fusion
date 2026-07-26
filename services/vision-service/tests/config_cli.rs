use std::net::SocketAddr;

use vision_service::config::HttpConfig;

#[test]
fn http_config_uses_default_listen_when_no_args_are_provided() {
    let config = HttpConfig::from_args(["vision-service"]).unwrap();

    assert_eq!(
        config.listen,
        "127.0.0.1:3000".parse::<SocketAddr>().unwrap()
    );
}

#[test]
fn http_config_parses_listen_flag() {
    let config = HttpConfig::from_args(["vision-service", "--listen", "127.0.0.1:4310"]).unwrap();

    assert_eq!(
        config.listen,
        "127.0.0.1:4310".parse::<SocketAddr>().unwrap()
    );
}

#[test]
fn http_config_rejects_unknown_args() {
    let error = HttpConfig::from_args(["vision-service", "--port", "4310"]).unwrap_err();

    assert!(error.contains("unknown argument: --port"));
}
