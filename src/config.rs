//! Runtime configuration, read once from the environment.

use std::{net::SocketAddr, path::PathBuf};

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub data_dir: PathBuf,
    /// Fixed first-run code. Without it a random one is printed to the log.
    pub setup_code: Option<String>,
    /// The address people and AIs use. Without it, the one a request came to.
    pub url: Option<String>,
    /// The image that scans a project on machines without an `avarx` program.
    pub image: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bind: SocketAddr::from(([127, 0, 0, 1], 8900)),
            data_dir: PathBuf::from("data"),
            setup_code: None,
            url: None,
            image: concat!("ghcr.io/budsft/avarx:", env!("CARGO_PKG_VERSION")).into(),
        }
    }
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|value| value.trim().to_owned()).filter(|value| !value.is_empty())
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let defaults = Self::default();
        let bind = match var("AVARX_BIND") {
            Some(value) => value
                .parse()
                .map_err(|error| format!("AVARX_BIND is not a host:port address: {error}"))?,
            None => defaults.bind,
        };
        let url = match var("AVARX_URL") {
            Some(value) => {
                let url = url::Url::parse(&value)
                    .ok()
                    .filter(|url| matches!(url.scheme(), "http" | "https") && url.path() == "/")
                    .ok_or("AVARX_URL has to be an address such as https://avarx.example.com")?;
                Some(url.as_str().trim_end_matches('/').to_owned())
            }
            None => None,
        };
        Ok(Self {
            bind,
            data_dir: var("AVARX_DATA_DIR").map_or(defaults.data_dir, PathBuf::from),
            setup_code: var("AVARX_SETUP_CODE"),
            url,
            image: var("AVARX_IMAGE").unwrap_or(defaults.image),
        })
    }

    pub fn database_path(&self) -> PathBuf {
        self.data_dir.join("avarx.db")
    }
}
