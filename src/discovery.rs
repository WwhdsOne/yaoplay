// SPDX-License-Identifier: LicenseRef-AGPL-3.0-only-OpenSSL
// Ported from chiaki-ng/lib/src/discovery.c and gui/src/discoverymanager.cpp.
use std::{
    collections::BTreeMap,
    io::{self, ErrorKind},
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    time::{Duration, Instant},
};

const PS4: (u16, &str) = (987, "00020020");
const PS5: (u16, &str) = (9302, "00030010");
const MAX_HOSTS: usize = 16;

#[derive(Clone, Debug, serde::Serialize)]
pub struct Host {
    pub ip: Ipv4Addr,
    pub name: String,
    pub id: String,
    pub ps5: bool,
    pub standby: bool,
    pub game: Option<String>,
}

fn socket() -> io::Result<UdpSocket> {
    for port in 9303..=9319 {
        match UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)) {
            Err(e) if e.kind() == ErrorKind::AddrInUse => continue,
            result => return result,
        }
    }
    UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
}

fn broadcasts() -> Vec<Ipv4Addr> {
    let mut ips = vec![Ipv4Addr::BROADCAST];
    let mut add = |addr: u32, mask: u32| {
        let ip = Ipv4Addr::from((addr | !mask).to_ne_bytes());
        if mask.count_ones() < 31 && !ip.is_loopback() && !ips.contains(&ip) {
            ips.push(ip);
        }
    };
    #[cfg(windows)]
    crate::windows::ipv4_addresses(&mut add);
    #[cfg(unix)]
    // SAFETY: getifaddrs owns each entry until freeifaddrs. Only read non-null IPv4 pairs.
    unsafe {
        let mut list = std::ptr::null_mut();
        if libc::getifaddrs(&mut list) == 0 {
            let mut current = list;
            while let Some(entry) = current.as_ref() {
                current = entry.ifa_next;
                let flags = entry.ifa_flags as i32;
                let needed = libc::IFF_UP | libc::IFF_RUNNING | libc::IFF_BROADCAST;
                if flags & (needed | libc::IFF_LOOPBACK) != needed
                    || entry.ifa_addr.is_null()
                    || entry.ifa_netmask.is_null()
                    || (*entry.ifa_addr).sa_family as i32 != libc::AF_INET
                {
                    continue;
                }
                let addr = (*entry.ifa_addr.cast::<libc::sockaddr_in>())
                    .sin_addr
                    .s_addr;
                let mask = (*entry.ifa_netmask.cast::<libc::sockaddr_in>())
                    .sin_addr
                    .s_addr;
                add(addr, mask);
            }
            libc::freeifaddrs(list);
        }
    }
    ips
}

fn parse(ip: Ipv4Addr, packet: &[u8]) -> Option<Host> {
    let mut lines = std::str::from_utf8(packet)
        .ok()?
        .trim_end_matches('\0')
        .lines();
    let mut status = lines.next()?.strip_prefix("HTTP/1.1 ")?.split_whitespace();
    let standby = match status.next()? {
        "200" => false,
        "620" => true,
        _ => return None,
    };
    let field = |name: &str| {
        lines
            .clone()
            .take_while(|line| !line.is_empty())
            .find_map(|line| {
                let (key, value) = line.split_once(':')?;
                let value = value.trim();
                (key.eq_ignore_ascii_case(name)
                    && !value.is_empty()
                    && !value.chars().any(char::is_control))
                .then_some(value)
            })
    };
    let id = field("host-id")?;
    if id.len() != 12 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let version = field("device-discovery-protocol-version")?;
    if version != PS4.1 && version != PS5.1 {
        return None;
    }
    let ps5 = version == PS5.1;
    Some(Host {
        ip,
        name: field("host-name")
            .unwrap_or(if ps5 { "PS5" } else { "PS4" })
            .into(),
        id: id.to_ascii_lowercase(),
        ps5,
        standby,
        game: field("running-app-name").map(str::to_owned),
    })
}

pub fn scan(target: Option<Ipv4Addr>) -> io::Result<Vec<Host>> {
    let socket = socket()?;
    socket.set_broadcast(target.is_none())?;
    let addresses = target.map_or_else(broadcasts, |ip| vec![ip]);
    for (port, version) in [PS4, PS5] {
        let query = format!("SRCH * HTTP/1.1\ndevice-discovery-protocol-version:{version}\n\0");
        let mut sent = false;
        let mut error = None;
        for &ip in &addresses {
            match socket.send_to(query.as_bytes(), (ip, port)) {
                Ok(_) => sent = true,
                Err(e) => error = Some(e),
            }
        }
        if !sent && let Some(e) = error {
            return Err(e);
        }
    }

    let mut hosts = BTreeMap::new();
    let mut buf = [0; 2048];
    let deadline = Instant::now() + Duration::from_secs(1);
    while hosts.len() < MAX_HOSTS {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        socket.set_read_timeout(Some(remaining))?;
        match socket.recv_from(&mut buf) {
            Ok((len, SocketAddr::V4(addr)))
                if len < buf.len() && target.is_none_or(|ip| ip == *addr.ip()) =>
            {
                if let Some(host) = parse(*addr.ip(), &buf[..len]) {
                    hosts.insert(host.id.clone(), host);
                }
            }
            Ok(_) => (),
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            // Winsock reports a closed UDP port for the other console model.
            #[cfg(windows)]
            Err(e) if e.kind() == ErrorKind::ConnectionReset => continue,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => break,
            Err(e) => return Err(e),
        }
    }
    Ok(hosts.into_values().collect())
}

pub fn wake(ip: Ipv4Addr, ps5: bool, key: &[u8; 16]) -> io::Result<()> {
    if ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "请指定单台主机的 IPv4 地址",
        ));
    }
    let key = std::str::from_utf8(key)
        .unwrap_or_default()
        .trim_end_matches('\0');
    if key.is_empty() || key.len() > 8 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "主机注册密钥无效，请重新配对",
        ));
    }
    let credential = u32::from_str_radix(key, 16).expect("validated hexadecimal key");
    let (port, version) = if ps5 { PS5 } else { PS4 };
    let packet = format!(
        "WAKEUP * HTTP/1.1\nclient-type:vr\nauth-type:R\nmodel:w\napp-type:r\n\
         user-credential:{credential}\ndevice-discovery-protocol-version:{version}\n\0"
    );
    socket()?.send_to(packet.as_bytes(), (ip, port))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const READY: &str = "HTTP/1.1 200 Ok\nhost-id:ABCD1234ef56\nhost-name:客厅\n\
        device-discovery-protocol-version:00030010\nrunning-app-name:游戏: 续篇\n\0";

    #[test]
    fn parses_standby_and_rejects_invalid_responses() {
        let ip = Ipv4Addr::LOCALHOST;
        let msg = b"HTTP/1.1 620 Standby\r\nHost-Id: 123456abcdef\r\ndevice-discovery-protocol-version:00020020\r\n";
        let host = parse(ip, msg).unwrap();
        assert!(host.standby && !host.ps5);
        assert_eq!(host.name, "PS4");
        assert!(host.game.is_none());
        for (before, after) in [
            ("200", "500"),
            ("ABCD", "ZZZZ"),
            ("ABCD", ""),
            ("00030010", "unknown"),
        ] {
            assert!(parse(ip, READY.replace(before, after).as_bytes()).is_none());
        }
    }

    #[test]
    fn rejects_invalid_wakeup_before_sending() {
        for key in [[0; 16], [b'1'; 16], [255; 16], *b"1234567x\0\0\0\0\0\0\0\0"] {
            assert!(wake(Ipv4Addr::LOCALHOST, false, &key).is_err());
        }
        assert!(wake(Ipv4Addr::BROADCAST, true, b"00000001\0\0\0\0\0\0\0\0").is_err());
    }

    #[test]
    fn loopback_scan_and_wake() {
        let ip = Ipv4Addr::LOCALHOST;
        let console = UdpSocket::bind((ip, 9302)).unwrap();
        console
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let scanner = std::thread::spawn(move || scan(Some(ip)).unwrap());
        let mut buf = [0; 512];
        let (len, from) = console.recv_from(&mut buf).unwrap();
        assert_eq!(
            &buf[..len],
            b"SRCH * HTTP/1.1\ndevice-discovery-protocol-version:00030010\n\0"
        );
        for _ in 0..2 {
            console.send_to(READY.as_bytes(), from).unwrap();
        }
        let hosts = scanner.join().unwrap();
        assert_eq!(hosts.len(), 1);
        let host = &hosts[0];
        assert!(host.ps5 && !host.standby);
        assert_eq!(host.ip, ip);
        assert_eq!(host.id, "abcd1234ef56");
        assert_eq!(host.name, "客厅");
        assert_eq!(host.game.as_deref(), Some("游戏: 续篇"));

        wake(ip, true, b"000000fa\0\0\0\0\0\0\0\0").unwrap();
        let (len, _) = console.recv_from(&mut buf).unwrap();
        assert_eq!(
            &buf[..len],
            b"WAKEUP * HTTP/1.1\nclient-type:vr\nauth-type:R\nmodel:w\napp-type:r\n\
            user-credential:250\ndevice-discovery-protocol-version:00030010\n\0"
        );
    }
}
