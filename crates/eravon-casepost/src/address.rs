#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Scheme {
    Http,
    Https,
}

impl Scheme {
    pub fn as_str(self) -> &'static str {
        match self {
            Scheme::Http => "http",
            Scheme::Https => "https",
        }
    }

    fn default_port(self) -> u16 {
        match self {
            Scheme::Http => 80,
            Scheme::Https => 443,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Target {
    pub scheme: Scheme,
    pub host: String,
    pub port: u16,
    pub path: String,
}

fn blank_or_control(s: &str) -> bool {
    s.chars().any(|c| c.is_control() || c.is_whitespace())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotAnAddress {
    Scheme,
    Port,
    Host,
    Shape,
}

pub fn read_address(url: &str) -> Result<Target, NotAnAddress> {
    let (scheme, rest) = url.trim().split_once("://").ok_or(NotAnAddress::Scheme)?;
    let scheme = match scheme.to_ascii_lowercase().as_str() {
        "http" => Scheme::Http,
        "https" => Scheme::Https,
        _ => return Err(NotAnAddress::Scheme),
    };
    let (authority, path) = match rest.find(['/', '?', '#']) {
        Some(i) if rest[i..].starts_with('/') => (&rest[..i], rest[i..].to_string()),
        Some(i) => (&rest[..i], format!("/{}", &rest[i..])),
        None => (rest, "/".to_string()),
    };
    if authority.contains('@') || blank_or_control(authority) || blank_or_control(&path) {
        return Err(NotAnAddress::Shape);
    }
    let port_of = |p: &str| p.parse::<u16>().map_err(|_| NotAnAddress::Port);
    let (host, port) = match authority.strip_prefix('[') {
        Some(inner) => {
            let (literal, after) = inner.split_once(']').ok_or(NotAnAddress::Host)?;
            literal.parse::<std::net::Ipv6Addr>().map_err(|_| NotAnAddress::Host)?;
            let port = match after {
                "" => scheme.default_port(),
                p => port_of(p.strip_prefix(':').ok_or(NotAnAddress::Host)?)?,
            };
            (&authority[..literal.len() + 2], port)
        }
        None => match authority.rsplit_once(':') {
            Some((h, p)) => (h, port_of(p)?),
            None => (authority, scheme.default_port()),
        },
    };
    if host.is_empty() {
        return Err(NotAnAddress::Host);
    }
    Ok(Target { scheme, host: host.to_ascii_lowercase(), port, path })
}

impl Target {
    pub fn authority(&self) -> String {
        if self.port == self.scheme.default_port() {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    pub fn url(&self) -> String {
        format!("{}://{}{}", self.scheme.as_str(), self.authority(), self.path)
    }
}

#[cfg(all(test, feature = "net"))]
mod tests {
    use super::*;

    #[test]
    fn an_address_reads_here_as_the_transport_reads_it() {
        let ones = ["https", "http", "HTTPS", "ws", "", "ftp"];
        let hosts = ["files.example", "Files.EXAMPLE", "127.0.0.1", "[::1]", "[::1", "[zz]", "a b.example", "user@files.example", "", "xn--fiq228c.example", "例.example", "a\tb.example", "[::ffff:1.2.3.4]"];
        let ports = ["", ":", ":80", ":443", ":8443", ":0", ":65535", ":65536", ":-1", ":x"];
        let paths = ["", "/", "/a/b", "?q=1", "#f", "/a?b#c", "/a b", "/例", "//x", "/%20"];
        let mut n = 0;
        for s in ones {
            for h in hosts {
                for p in ports {
                    for path in paths {
                        for sep in ["://", ":/"] {
                            let url = format!(" {s}{sep}{h}{p}{path}");
                            let mine = read_address(&url).ok().map(|t| (t.scheme.as_str().to_string(), t.host.clone(), t.port, t.path.clone(), t.authority()));
                            let theirs = eravon_net::read_address(&url).ok().map(|t| (t.scheme.as_str().to_string(), t.host.clone(), t.port, t.path.clone(), t.authority()));
                            assert_eq!(mine, theirs, "victim: one whose station opens on one machine and is called no address on another: {url:?}");
                            n += usize::from(mine.is_some());
                        }
                    }
                }
            }
        }
        assert!(n > 500, "{n}");
    }
}
