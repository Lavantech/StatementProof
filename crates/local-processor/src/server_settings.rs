use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use http::Uri;
use serde::Deserialize;

const PORT: u16 = 8420;
const THIS_COMPUTER: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerSettings {
    pub listen: SocketAddr,
    pub address: Option<HomeAddress>,
    pub assistant_key_file: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeAddress {
    authority: String,
    host: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WrittenServer {
    #[serde(default = "this_computer")]
    pub(crate) listen: SocketAddr,
    pub(crate) address: Option<String>,
    pub(crate) assistant_key_file: PathBuf,
}

impl HomeAddress {
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let uri: Uri = text.parse().ok()?;
        let authority = uri.authority()?;
        let names_only_a_server = uri.path() == "/" && uri.query().is_none();
        let is_safe = uri.scheme_str() == Some("https") && !authority.as_str().contains('@');
        (is_safe && names_only_a_server).then(|| Self {
            authority: authority.as_str().to_ascii_lowercase(),
            host: authority.host().to_ascii_lowercase(),
        })
    }

    #[must_use]
    pub fn url(&self) -> String {
        format!("https://{}", self.authority)
    }
}

#[must_use]
pub fn known_hosts(address: Option<&HomeAddress>) -> Vec<String> {
    let of_the_home = address.map(|address| address.host.clone());
    THIS_COMPUTER
        .into_iter()
        .map(str::to_owned)
        .chain(of_the_home)
        .collect()
}

fn this_computer() -> SocketAddr {
    (Ipv4Addr::LOCALHOST, PORT).into()
}
