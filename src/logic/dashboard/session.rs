use crate::logic::config::wivrn_config;
use std::fs;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv6Addr, SocketAddr, TcpStream};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

const TCP_TABLES: &[&str] = &["/proc/net/tcp", "/proc/net/tcp6"];
const ESTABLISHED: &str = "01";
const PROBE_PORT: u16 = 9;
const PROBE_TIMEOUT: Duration = Duration::from_millis(700);

static ANSWERED: Mutex<Vec<IpAddr>> = Mutex::new(Vec::new());

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Link {
    None,
    Usb,
    Wifi,
}

impl Link {
    pub fn key(self) -> &'static str {
        match self {
            Link::None => "",
            Link::Usb => "dashboard_link_usb",
            Link::Wifi => "dashboard_link_wifi",
        }
    }
}

fn lock_answered() -> MutexGuard<'static, Vec<IpAddr>> {
    ANSWERED.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn parse_ip(hex: &str) -> Option<IpAddr> {
    let bytes: Vec<u8> = (0..hex.len())
    .step_by(2)
    .map(|i| hex.get(i..i + 2).and_then(|pair| u8::from_str_radix(pair, 16).ok()))
    .collect::<Option<_>>()?;
    let swapped: Vec<u8> = bytes.chunks(4).flat_map(|word| word.iter().rev().copied()).collect();
    match swapped.len() {
        4 => <[u8; 4]>::try_from(swapped.as_slice()).ok().map(IpAddr::from),
        16 => {
            let v6 = Ipv6Addr::from(<[u8; 16]>::try_from(swapped.as_slice()).ok()?);
            Some(v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(IpAddr::V6(v6)))
        }
        _ => None,
    }
}

fn peers() -> Vec<IpAddr> {
    let port_hex = format!("{:04X}", wivrn_config::port());
    TCP_TABLES
    .iter()
    .filter_map(|path| fs::read_to_string(path).ok())
    .flat_map(|text| {
        text.lines()
        .skip(1)
        .filter_map(|line| {
            let parts: Vec<&str> = line.split_whitespace().collect();
            let (_, local_port) = parts.get(1)?.rsplit_once(':')?;
            let (remote_ip, _) = parts.get(2)?.rsplit_once(':')?;
            (local_port == port_hex && *parts.get(3)? == ESTABLISHED).then(|| parse_ip(remote_ip))?
        })
        .collect::<Vec<_>>()
    })
    .collect()
}

fn answers(ip: IpAddr) -> bool {
    match TcpStream::connect_timeout(&SocketAddr::new(ip, PROBE_PORT), PROBE_TIMEOUT) {
        Ok(_) => true,
        Err(err) => err.kind() == ErrorKind::ConnectionRefused,
    }
}

pub fn link() -> Link {
    let peers = peers();
    if peers.iter().any(IpAddr::is_loopback) {
        return Link::Usb;
    }
    let mut answered = lock_answered();
    for ip in peers {
        if answers(ip) {
            if !answered.contains(&ip) {
                answered.push(ip);
            }
            return Link::Wifi;
        }
        if !answered.contains(&ip) {
            return Link::Wifi;
        }
    }
    Link::None
}

pub fn stale_session() -> bool {
    !peers().is_empty()
}
