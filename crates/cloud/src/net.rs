use std::net::{SocketAddr, ToSocketAddrs};

pub fn ordered(addrs: impl IntoIterator<Item = SocketAddr>) -> Vec<SocketAddr> {
    let (mut first, rest): (Vec<_>, Vec<_>) = addrs.into_iter().partition(SocketAddr::is_ipv4);
    first.extend(rest);
    first
}

fn resolve(netloc: &str) -> std::io::Result<Vec<SocketAddr>> {
    Ok(ordered(netloc.to_socket_addrs()?))
}

pub fn builder() -> ureq::AgentBuilder {
    ureq::AgentBuilder::new().resolver(resolve)
}

#[cfg(test)]
mod tests {
    use super::ordered;

    #[test]
    fn ipv4_comes_first() {
        let addrs = ["[2606:4700::1]:443", "1.2.3.4:443", "[2606:4700::2]:443", "5.6.7.8:443"].map(|a| a.parse().unwrap());
        let sorted: Vec<String> = ordered(addrs).iter().map(ToString::to_string).collect();
        assert_eq!(sorted, ["1.2.3.4:443", "5.6.7.8:443", "[2606:4700::1]:443", "[2606:4700::2]:443"]);
    }
}
