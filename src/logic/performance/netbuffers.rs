use std::fs;
use std::path::Path;

const TARGET: u64 = 26214400;
const FILE: &str = "/etc/sysctl.d/99-yakuda-connect-wivrn.conf";
const VALUES: [&str; 2] = ["/proc/sys/net/core/rmem_max", "/proc/sys/net/core/wmem_max"];

pub fn is_done() -> bool {
    Path::new(FILE).is_file() && VALUES.iter().all(|path| value(path).is_some_and(|value| value >= TARGET))
}

pub fn script() -> String {
    [
        "set -e".to_string(),
        format!("cat > {FILE} <<'YKEOF'"),
        "# Angelegt von yakuda-connect.".to_string(),
        "# Groessere UDP-Socket-Puffer fuer das WiVRn-Videostreaming.".to_string(),
        format!("# Entfernen mit:  sudo rm {FILE}"),
        format!("net.core.rmem_max = {TARGET}"),
        format!("net.core.wmem_max = {TARGET}"),
        "YKEOF".to_string(),
        format!("chmod 0644 {FILE}"),
        format!("sysctl -w net.core.rmem_max={TARGET} net.core.wmem_max={TARGET}\n"),
    ]
    .join("\n")
}

fn value(path: &str) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}
