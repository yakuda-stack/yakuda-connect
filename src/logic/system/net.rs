use crate::logic::system::shell;
use std::fs;
use std::net::UdpSocket;

const HOSTNAME_FILE: &str = "/etc/hostname";
const PROBE_ADDR: &str = "192.168.255.255:9";

pub fn local_ip() -> String {
    UdpSocket::bind("0.0.0.0:0")
    .and_then(|socket| {
        socket.connect(PROBE_ADDR)?;
        socket.local_addr()
    })
    .map(|addr| addr.ip().to_string())
    .unwrap_or_default()
}

pub fn hostname() -> String {
    let name = fs::read_to_string(HOSTNAME_FILE).map(|text| text.trim().to_string()).unwrap_or_default();
    if !name.is_empty() {
        return name;
    }
    shell::run("uname", &["-n"]).trim().to_string()
}
