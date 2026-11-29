use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Only IANA-global unicast addresses may be connected to. Non-global
/// special-purpose ranges are denied even when their shape looks unicast.
pub fn is_global(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => !v4_blocked(v),
        IpAddr::V6(v) => !v6_blocked(v),
    }
}

fn v4_blocked(v: Ipv4Addr) -> bool {
    let [a, b, c, d] = v.octets();
    a == 0 // 0.0.0.0/8 ("this network")
        || v.is_loopback()
        || v.is_private()
        || v.is_link_local()
        || v.is_multicast()
        || a >= 240 // 240.0.0.0/4 plus broadcast
        || (a == 100 && (64..128).contains(&b)) // 100.64.0.0/10 CGNAT
        // 192.0.0.0/24 IETF assignments except 192.0.0.9/32 (PCP, RFC 7723) and
        // 192.0.0.10/32 (TURN, RFC 8155): IANA Globally Reachable=True. The rest
        // of /24, 192.0.2.0/24 docs and 192.88.99.0/24 stay denied.
        || (a == 192
            && ((b == 0 && ((c == 0 && !(d == 9 || d == 10)) || c == 2))
                || (b == 88 && c == 99)))
        || (a == 198 && (b == 18 || b == 19 || (b == 51 && c == 100)))
        || (a == 203 && b == 0 && c == 113)
}

fn v6_blocked(v: Ipv6Addr) -> bool {
    let s = v.segments();
    v.is_unspecified()
        || v.is_loopback()
        || v.is_multicast()
        || v.is_unicast_link_local()
        || v.is_unique_local()
        || v.to_ipv4().is_some() // IPv4-mapped and IPv4-compatible
        // 64:ff9b::/32 NAT64 sub-blocks are non-global EXCEPT the RFC 6052
        // well-known /96 (64:ff9b::/96, IANA GR=True) whose embedded IPv4
        // (last 32 bits, s[6]/s[7]) is itself globally reachable. Private or
        // non-global embedded IPv4, RFC 8215 64:ff9b:1::/48 and every other
        // sub-block stay denied.
        || ((s[0] == 0x0064 && s[1] == 0xff9b)
            && (s[..6] != [0x0064, 0xff9b, 0, 0, 0, 0]
                || v4_blocked(Ipv4Addr::new(
                    (s[6] >> 8) as u8,
                    s[6] as u8,
                    (s[7] >> 8) as u8,
                    s[7] as u8,
                ))))
        || s[0] == 0x5f00 // 5f00::/16 SRv6 SIDs, RFC 9602 / IANA non-global
        // 100::/64 + 100:0:0:1::/64 dummy prefix (RFC 9780), IANA non-global
        || s[0] == 0x0100 && s[1] == 0 && s[2] == 0 && (s[3] == 0 || s[3] == 1)
        || (s[0] == 0x2001 && s[1] <= 0x01ff) // 2001::/23 IETF assignments (conservative)
        || (s[0] == 0x2001 && s[1] == 0x0db8) // 2001:db8::/32 documentation
        || s[0] == 0x2002 // 2002::/16 6to4
        || (s[0] == 0x3fff && s[1] <= 0x0fff) // 3fff::/20 documentation
        || (s[0] >= 0xfec0 && s[0] <= 0xfeff) // fec0::/10 deprecated site-local
        || (s[..6] == [0, 0, 0, 0, 0xffff, 0]) // ::ffff:0:0/96 IPv4-translated
}
