use socks5_impl::Address;
use std::net::{IpAddr, SocketAddr};

/// Resolve once. Callers must connect/send to these numeric addresses directly.
pub(super) async fn resolve(destination: &Address) -> std::io::Result<Vec<SocketAddr>> {
    match destination {
        Address::SocketAddress(addr) => Ok(public_endpoint(*addr).into_iter().collect()),
        Address::DomainAddress(host, port) => {
            let host = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host);
            Ok(tokio::net::lookup_host((host, *port)).await?.filter_map(public_endpoint).collect())
        }
    }
}

fn public_endpoint(addr: SocketAddr) -> Option<SocketAddr> {
    let ip = addr.ip().to_canonical();
    // Conservative global unicast policy. Exclude special-purpose allocations
    // (including transition mechanisms) even where individual exceptions exist.
    let public = match ip {
        IpAddr::V4(v4) => !matches!(
            v4.octets(),
            [0 | 10 | 127 | 224..=255, ..]
            | [100, 64..=127, ..] // shared address space
            | [169, 254, ..]
            | [172, 16..=31, ..]
            | [192, 0, 0 | 2, _]
            | [192, 31, 196, _]
            | [192, 52, 193, _]
            | [192, 88, 99, _]
            | [192, 168, ..]
            | [192, 175, 48, _]
            | [198, 18..=19, ..]
            | [198, 51, 100, _]
            | [203, 0, 113, _]
        ),
        IpAddr::V6(v6) => {
            let segments = v6.segments();
            // 2000::/3 except protocol assignments, documentation, 6to4 and AS112.
            (0x2000..=0x3fff).contains(&segments[0])
                && !matches!(
                    segments,
                    [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x2002, ..] | [0x2620, 0x4f, 0x8000, ..] | [0x3fff, 0..=0xfff, ..]
                )
        }
    };
    (public && addr.port() != 0).then(|| SocketAddr::new(ip, addr.port()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_prefix_boundaries_precise() {
        assert!(public_endpoint("192.0.1.1:443".parse().unwrap()).is_some());
        assert!(public_endpoint("192.0.0.1:443".parse().unwrap()).is_none());
        assert!(public_endpoint("192.0.2.1:443".parse().unwrap()).is_none());
    }

    #[test]
    fn filters_special_addresses_on_every_port() {
        for port in [53, 443, 5353] {
            for ip in [
                "0.0.0.0",
                "10.0.0.1",
                "100.64.0.1",
                "127.0.0.1",
                "169.254.1.1",
                "172.31.1.1",
                "192.168.0.1",
                "192.0.0.1",
                "198.19.1.1",
                "203.0.113.1",
                "224.0.0.1",
                "255.255.255.255",
                "::",
                "::1",
                "fd00::1",
                "fe80::1",
                "ff02::1",
                "64:ff9b::1",
                "2001:db8::1",
                "2002::1",
                "3fff::1",
            ] {
                let ip = ip.parse::<IpAddr>().unwrap();
                assert!(public_endpoint(SocketAddr::new(ip, port)).is_none(), "{ip}");
                if let IpAddr::V4(v4) = ip {
                    assert!(public_endpoint(SocketAddr::new(v4.to_ipv6_mapped().into(), port)).is_none());
                }
            }
        }
    }

    #[tokio::test]
    async fn returns_only_canonical_public_endpoints() {
        let ip = "8.8.8.8:53".parse::<SocketAddr>().unwrap();
        let v6 = "[2606:4700:4700::1111]:443".parse::<SocketAddr>().unwrap();
        assert_eq!(public_endpoint(v6), Some(v6));
        assert_eq!(public_endpoint(ip), Some(ip));
        assert_eq!(public_endpoint("[::ffff:8.8.8.8]:53".parse().unwrap()), Some(ip));
        assert!(resolve(&Address::DomainAddress("127.0.0.1".into(), 53)).await.unwrap().is_empty());
    }
}
