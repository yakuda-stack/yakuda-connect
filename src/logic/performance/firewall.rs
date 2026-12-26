use crate::logic::config::settings;
use crate::logic::system::shell;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

const PORT: u16 = 9757;
const MDNS_PORT: u16 = 5353;
const UFW_PROFILE_PATH: &str = "/etc/ufw/applications.d/wivrn";
const UFW_PROFILE: &str = "[WiVRn]\\ntitle=WiVRn server\\ndescription=WiVRn OpenXR streaming server\\nports=9757\\n";
const UFW_RULES: &str = "/etc/ufw/user.rules";
const UFW_FAILED_KEY: &str = "performance_ufw_failed";
const RULE_NAME: &str = "wivrn";
const FIREWALLD_SERVICES: [&str; 2] = ["/usr/lib/firewalld/services/wivrn.xml", "/etc/firewalld/services/wivrn.xml"];
const FIREWALLD_CONF: &str = "/etc/firewalld/firewalld.conf";
const FIREWALLD_ZONES: &str = "/etc/firewalld/zones";
const FIREWALLD_DONE_KEY: &str = "performance_firewalld_done";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Firewalld,
    Ufw,
    Nftables,
    Iptables,
    None,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Firewalld => "firewalld",
            Kind::Ufw => "ufw",
            Kind::Nftables => "nftables",
            Kind::Iptables => "iptables",
            Kind::None => "",
        }
    }
}

pub fn detect() -> Kind {
    let firewalld = shell::find_in_path("firewall-cmd");
    if firewalld && (shell::run("firewall-cmd", &["--state"]).trim() == "running" || service_active("firewalld")) {
        return Kind::Firewalld;
    }
    if shell::system_tool("ufw").is_some() {
        return Kind::Ufw;
    }
    if shell::system_tool("nft").is_some() && service_active("nftables") {
        return Kind::Nftables;
    }
    if shell::system_tool("iptables").is_some() && service_active("iptables") {
        return Kind::Iptables;
    }
    if firewalld { Kind::Firewalld } else { Kind::None }
}

pub fn is_done(kind: Kind) -> bool {
    match kind {
        Kind::Ufw => ufw_done(),
        Kind::Firewalld => firewalld_done(),
        _ => false,
    }
}

pub fn remember(kind: Kind, ok: bool) {
    match kind {
        Kind::Ufw => settings::set(UFW_FAILED_KEY, if ok { "false" } else { "true" }),
        Kind::Firewalld => settings::set(FIREWALLD_DONE_KEY, if ok { "true" } else { "false" }),
        _ => {}
    }
}

pub fn script(kind: Kind) -> Option<String> {
    match kind {
        Kind::Ufw => Some(format!("printf '{UFW_PROFILE}' > {UFW_PROFILE_PATH} && ufw allow wivrn && ufw allow {MDNS_PORT}/udp")),
        Kind::Firewalld => Some(
            [
                "set -e; ".to_string(),
                "if firewall-cmd --permanent --get-services | tr ' ' '\\n' | grep -qx wivrn; then ".to_string(),
                "  firewall-cmd --permanent --add-service=wivrn; ".to_string(),
                "else ".to_string(),
                format!("  firewall-cmd --permanent --add-port={PORT}/tcp; "),
                format!("  firewall-cmd --permanent --add-port={PORT}/udp; "),
                "fi; ".to_string(),
                "firewall-cmd --permanent --add-service=mdns || ".to_string(),
                format!("firewall-cmd --permanent --add-port={MDNS_PORT}/udp; "),
                "firewall-cmd --reload".to_string(),
            ]
            .concat(),
        ),
        _ => None,
    }
}

fn ufw_done() -> bool {
    if !profile_has_name(&fs::read_to_string(UFW_PROFILE_PATH).unwrap_or_default()) {
        return false;
    }
    match fs::read_to_string(UFW_RULES) {
        Ok(rules) => rule_has_name(&rules),
        Err(_) => settings::get(UFW_FAILED_KEY).as_deref() != Some("true"),
    }
}

fn profile_has_name(profile: &str) -> bool {
    let mut lines = profile.lines().map(str::trim).skip_while(|line| !line.eq_ignore_ascii_case(&format!("[{RULE_NAME}]"))).skip(1);
    lines.by_ref().take_while(|line| !line.starts_with('[')).any(|line| line.strip_prefix("ports=").is_some_and(|ports| ports.trim() == PORT.to_string()))
}

fn rule_has_name(rules: &str) -> bool {
    rules
        .lines()
        .filter_map(|line| line.strip_prefix("### tuple ### allow "))
        .any(|rule| rule.split_whitespace().any(|word| word.eq_ignore_ascii_case(RULE_NAME)))
}

fn firewalld_done() -> bool {
    let has_service = FIREWALLD_SERVICES.iter().any(|path| Path::new(path).is_file());
    let conf = fs::read_to_string(FIREWALLD_CONF).unwrap_or_default();
    match fs::read_to_string(format!("{FIREWALLD_ZONES}/{}.xml", default_zone(&conf))) {
        Ok(xml) => zone_allows(&xml, has_service),
        Err(err) if err.kind() == ErrorKind::PermissionDenied => settings::get(FIREWALLD_DONE_KEY).as_deref() == Some("true"),
        Err(_) => false,
    }
}

fn default_zone(conf: &str) -> &str {
    conf.lines()
        .find_map(|line| line.trim().strip_prefix("DefaultZone="))
        .map(str::trim)
        .filter(|zone| !zone.is_empty())
        .unwrap_or("public")
}

fn zone_allows(xml: &str, has_service: bool) -> bool {
    xml.split('<').any(|tag| {
        if has_service {
            tag.starts_with("service ") && tag.contains(&format!("name=\"{RULE_NAME}\""))
        } else {
            tag.starts_with("port ") && tag.contains(&format!("port=\"{PORT}\""))
        }
    })
}

fn service_active(unit: &str) -> bool {
    shell::run_ok("systemctl", &["is-active", "--quiet", unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ufw_uses_the_rule_name_that_wivrn_expects() {
        let expected = concat!(
            r"printf '[WiVRn]\ntitle=WiVRn server\ndescription=WiVRn OpenXR streaming server\nports=9757\n' > /etc/ufw/applications.d/wivrn",
            " && ufw allow wivrn && ufw allow 5353/udp"
        );
        assert_eq!(script(Kind::Ufw).as_deref(), Some(expected));
    }

    #[test]
    fn firewalld_uses_the_wivrn_service() {
        let script = script(Kind::Firewalld).unwrap();
        assert!(script.contains("grep -qx wivrn; then   firewall-cmd --permanent --add-service=wivrn; else"));
        assert!(script.ends_with("firewall-cmd --reload"));
    }

    #[test]
    fn other_firewalls_are_never_changed() {
        assert!(script(Kind::Nftables).is_none());
        assert!(script(Kind::Iptables).is_none());
        assert!(script(Kind::None).is_none());
    }

    #[test]
    fn reads_the_firewalld_zone() {
        assert_eq!(default_zone("# x\nDefaultZone=home\n"), "home");
        assert_eq!(default_zone(""), "public");
        assert!(zone_allows("<zone>\n  <service name=\"wivrn\"/>\n</zone>", true));
        assert!(!zone_allows("<zone><service name=\"ssh\"/></zone>", true));
    }

    #[test]
    fn an_open_port_without_the_name_is_not_enough() {
        let port = "<zone><port protocol=\"tcp\" port=\"9757\"/></zone>";
        assert!(!zone_allows(port, true));
        assert!(zone_allows(port, false));
        assert!(!rule_has_name("### tuple ### allow any 9757 0.0.0.0/0 any 0.0.0.0/0 in\n"));
        assert!(rule_has_name("### tuple ### allow any 9757 0.0.0.0/0 any 0.0.0.0/0 WiVRn - in\n"));
        assert!(!rule_has_name("### tuple ### deny any 9757 0.0.0.0/0 any 0.0.0.0/0 WiVRn - in\n"));
    }

    #[test]
    fn the_profile_needs_name_and_port() {
        assert!(profile_has_name(&UFW_PROFILE.replace("\\n", "\n")));
        assert!(!profile_has_name("[Other]\nports=9757\n"));
        assert!(!profile_has_name("[WiVRn]\nports=1234\n"));
        assert!(!profile_has_name(""));
    }
}
