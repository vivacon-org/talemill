//! The way to the internet, the same for every plug-in that asks a website. Always ask with `get`, `post`
//! or `settings` from here, never with `ureq` directly: they say first who does the secret writing of https.
use std::net::UdpSocket;
use std::sync::{LazyLock, Once};
use ureq::config::{ConfigBuilder, IpFamily};
use ureq::http::{self, Uri};
use ureq::typestate::{AgentScope, WithBody, WithoutBody};
use ureq::{Agent, RequestBuilder};

pub use ureq;

/// Without this the first question over https would break the program.
fn ready() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // "deprecated" because it has no keys that a quantum computer could not break; aws-lc has them, for a
        // minute more in every whole build. If somebody was quicker, theirs is just as good
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

pub fn get<T>(url: T) -> RequestBuilder<WithoutBody>
where
    Uri: TryFrom<T>,
    <Uri as TryFrom<T>>::Error: Into<http::Error>,
{
    ready();
    ureq::get(url)
}

pub fn post<T>(url: T) -> RequestBuilder<WithBody>
where
    Uri: TryFrom<T>,
    <Uri as TryFrom<T>>::Error: Into<http::Error>,
{
    ready();
    ureq::post(url)
}

/// For somebody who asks the same website again and again and keeps the connection.
pub fn settings() -> ConfigBuilder<AgentScope> {
    ready();
    Agent::config_builder()
}

/// Many homes have no working IPv6, although the computer believes it. Then every question
/// waits five seconds before it takes the other way: 5.0 instead of 1.0 seconds for Wikipedia.
/// So IPv4 is taken wherever there is one.
pub fn family() -> IpFamily {
    static WAY: LazyLock<IpFamily> = LazyLock::new(|| {
        // this only asks the computer for a way; nothing is sent
        let way = UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("1.1.1.1:443"));
        if way.is_ok() { IpFamily::Ipv4Only } else { IpFamily::Any }
    });
    *WAY
}
