use std::net::IpAddr;

use ureq::http::Uri;

const NAMES_INSIDE_A_HOME_NETWORK: [&str; 5] =
    [".local", ".lan", ".internal", ".home.arpa", ".localhost"];

pub(crate) fn is_local(address: &str) -> bool {
    let Ok(uri) = address.parse::<Uri>() else {
        return false;
    };
    let is_web_address = matches!(uri.scheme_str(), Some("http" | "https"));
    is_web_address && uri.host().is_some_and(is_local_host)
}

fn is_local_host(host: &str) -> bool {
    let number = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(address) = number.parse::<IpAddr>() {
        return address.is_loopback()
            || match address {
                IpAddr::V4(address) => address.is_private(),
                IpAddr::V6(address) => address.is_unique_local(),
            };
    }
    let is_a_name = host.starts_with(|first: char| first.is_ascii_alphabetic());
    let host = host.to_ascii_lowercase();
    is_a_name
        && (!host.contains('.')
            || NAMES_INSIDE_A_HOME_NETWORK
                .iter()
                .any(|ending| host.ends_with(ending)))
}
