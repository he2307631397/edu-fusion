use std::net::SocketAddr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpConfig {
    pub listen: SocketAddr,
}

impl HttpConfig {
    pub fn from_args<I, S>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut config = Self::default();
        let mut args = args.into_iter();
        let _program = args.next();

        while let Some(arg) = args.next() {
            match arg.as_ref() {
                "--listen" => {
                    let listen = args
                        .next()
                        .ok_or_else(|| "missing value for --listen".to_string())?;
                    config.listen = listen
                        .as_ref()
                        .parse()
                        .map_err(|error| format!("invalid --listen address: {error}"))?;
                }
                unknown => return Err(format!("unknown argument: {unknown}")),
            }
        }

        Ok(config)
    }
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            listen: "127.0.0.1:3000".parse().expect("default listen address"),
        }
    }
}
