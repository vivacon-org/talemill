//! The way to the internet, the same for every plug-in that asks a website.
use std::net::UdpSocket;
use std::sync::LazyLock;
use ureq::config::IpFamily;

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
