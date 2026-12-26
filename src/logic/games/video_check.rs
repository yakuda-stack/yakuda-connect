use crate::logic::games::prefix::Prefix;
use crate::logic::games::{proton, registry, steam_config, vrchat};
use crate::logic::system::{i18n, shell};
use std::fs;
use std::path::Path;

pub const AVPRO: &str = "--enable-avpro-in-proton";
pub const NVIDIA: &str = "LIBVA_DRIVER_NAME=nvidia NVD_BACKEND=direct";

const NVIDIA_DRIVERS: [&str; 4] = [
    "/usr/lib/dri/nvidia_drv_video.so",
    "/usr/lib64/dri/nvidia_drv_video.so",
    "/usr/lib/x86_64-linux-gnu/dri/nvidia_drv_video.so",
    "/usr/lib64/dri-nonfree/nvidia_drv_video.so",
];
const YOUTUBE: &str = "https://www.youtube.com/generate_204";
const GIGABYTE: u64 = 1_000_000_000;
const LOW_SPACE: u64 = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Good,
    Warn,
    Bad,
    Info,
}

pub struct Finding {
    pub title: &'static str,
    pub state: State,
    pub detail: String,
    pub fix: &'static str,
}

pub struct Options {
    pub saved: String,
    pub pending: String,
    pub vendor: String,
}

pub fn run(prefix: &Prefix, options: &Options) -> Vec<Finding> {
    let (head, tail) = vrchat::log(prefix).unwrap_or_default();
    let played = playback(&tail);
    [
        Some(last_video(&tail, played)),
        Some(launch(options, played)),
        untrusted(prefix),
        nvidia(options, played),
        Some(proton_build(played)),
        clock(),
        Some(tools(prefix)),
        youtube(),
        space(prefix),
        build(&head),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub fn problems(findings: &[Finding]) -> usize {
    findings.iter().filter(|finding| matches!(finding.state, State::Warn | State::Bad)).count()
}

fn found(title: &'static str, state: State, detail: String) -> Finding {
    Finding { title, state, detail, fix: "" }
}

fn text(title: &'static str, state: State, key: &str) -> Finding {
    found(title, state, i18n::tr(key))
}

fn playback(log: &str) -> Option<bool> {
    match (log.rfind("Using playback path:"), log.rfind("Error: Loading failed")) {
        (None, None) => None,
        (played, failed) => Some(played > failed),
    }
}

fn last_video(log: &str, played: Option<bool>) -> Finding {
    let host = log.rfind("resolved to '").and_then(|at| host(&log[at + "resolved to '".len()..]));
    let (state, key) = match played {
        Some(true) => (State::Good, "vrccheck_video_ok"),
        Some(false) => (State::Bad, "vrccheck_video_failed"),
        None => (State::Info, "vrccheck_video_none"),
    };
    let detail = match host {
        Some(host) if played.is_some() => format!("{host} · {}", i18n::tr(key)),
        _ => i18n::tr(key),
    };
    found("vrccheck_video", state, detail)
}

fn host(url: &str) -> Option<String> {
    let name = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?.split(['/', '\'', '?', ':', '\n']).next()?;
    let is_name = name.contains(|letter: char| letter.is_ascii_alphabetic()) && !name.contains(['@', '[']);
    let labels: Vec<&str> = name.rsplit('.').take(2).collect();
    (is_name && labels.len() == 2).then(|| format!("{}.{}", labels[1], labels[0]))
}

fn launch(options: &Options, played: Option<bool>) -> Finding {
    if options.saved.contains(AVPRO) {
        text("vrccheck_launch", State::Good, "vrccheck_launch_ok")
    } else if options.pending.contains(AVPRO) {
        text("vrccheck_launch", State::Warn, "vrccheck_pending")
    } else {
        let state = if played == Some(true) { State::Warn } else { State::Bad };
        Finding { fix: AVPRO, ..text("vrccheck_launch", state, "vrccheck_launch_missing") }
    }
}

fn untrusted(prefix: &Prefix) -> Option<Finding> {
    let data = fs::read(prefix.registry()).ok()?;
    Some(match registry::vrchat_flag(&data, &["allow", "untrusted"])? {
        true => text("vrccheck_untrusted", State::Good, "vrccheck_untrusted_on"),
        false => text("vrccheck_untrusted", State::Warn, "vrccheck_untrusted_off"),
    })
}

fn nvidia(options: &Options, played: Option<bool>) -> Option<Finding> {
    if options.vendor != "nvidia" {
        return None;
    }
    let title = "vrccheck_nvidia";
    let on = |options: &str| NVIDIA.split(' ').all(|part| options.contains(part));
    let driver = NVIDIA_DRIVERS.iter().any(|path| Path::new(path).is_file());
    Some(if on(&options.saved) && !driver {
        text(title, State::Warn, "vrccheck_nvidia_driver")
    } else if on(&options.saved) {
        text(title, State::Good, "vrccheck_nvidia_on")
    } else if on(&options.pending) {
        text(title, State::Warn, "vrccheck_pending")
    } else if played == Some(false) {
        Finding { fix: NVIDIA, ..text(title, State::Warn, "vrccheck_nvidia_try") }
    } else {
        text(title, State::Info, "vrccheck_nvidia_off")
    })
}

fn proton_build(played: Option<bool>) -> Finding {
    let id = steam_config::proton(vrchat::APPID);
    let name = match &id {
        Some(id) => proton::installed().into_iter().find(|proton| proton.id == *id).map_or_else(|| id.clone(), |proton| proton.name),
        None => i18n::tr("games_proton_default"),
    };
    let rtsp = format!("{name} {}", id.unwrap_or_default()).to_lowercase().contains("rtsp");
    let (state, key) = match played {
        _ if rtsp => (State::Good, ""),
        Some(true) => (State::Good, "vrccheck_proton_works"),
        Some(false) => (State::Warn, "vrccheck_proton_try"),
        None => (State::Info, "vrccheck_proton_untested"),
    };
    found("vrccheck_proton", state, if key.is_empty() { name } else { format!("{name} · {}", i18n::tr(key)) })
}

fn clock() -> Option<Finding> {
    match shell::run("timedatectl", &["show", "-p", "NTPSynchronized", "--value"]).trim() {
        "yes" => Some(text("vrccheck_clock", State::Good, "vrccheck_clock_ok")),
        "no" => Some(text("vrccheck_clock", State::Bad, "vrccheck_clock_bad")),
        _ => None,
    }
}

fn tools(prefix: &Prefix) -> Finding {
    if vrchat::data_dir(prefix).join("Tools/yt-dlp.exe").is_file() {
        text("vrccheck_tools", State::Good, "vrccheck_tools_ok")
    } else {
        text("vrccheck_tools", State::Warn, "vrccheck_tools_missing")
    }
}

fn youtube() -> Option<Finding> {
    if !shell::find_in_path("curl") {
        return None;
    }
    let answer = shell::run_long("curl", &["-s", "-o", "/dev/null", "--max-time", "8", "-w", "%{http_code}", YOUTUBE]);
    let reached = answer.trim().parse::<u16>().is_ok_and(|code| (200..500).contains(&code));
    let (state, key) = if reached { (State::Good, "vrccheck_youtube_ok") } else { (State::Bad, "vrccheck_youtube_bad") };
    Some(text("vrccheck_youtube", state, key))
}

fn space(prefix: &Prefix) -> Option<Finding> {
    let free: u64 = shell::run("df", &["-B1", "--output=avail", &prefix.user().to_string_lossy()]).lines().last()?.trim().parse().ok()?;
    let free = free / GIGABYTE;
    let (state, key) = if free < LOW_SPACE { (State::Warn, "vrccheck_space_low") } else { (State::Good, "vrccheck_space_ok") };
    Some(found("vrccheck_space", state, i18n::tr(key).replace("{n}", &free.to_string())))
}

fn build(log: &str) -> Option<Finding> {
    let parts: Vec<&str> = ["VRChat Build:", "Graphics Device Name:"]
    .iter()
    .filter_map(|name| Some(log.split_once(name)?.1.lines().next()?.trim()))
    .collect();
    (!parts.is_empty()).then(|| found("vrccheck_build", State::Info, parts.join(" · ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_attempt_counts() {
        assert_eq!(playback("nothing"), None);
        assert_eq!(playback("Error: Loading failed. x\nUsing playback path: MF"), Some(true));
        assert_eq!(playback("Using playback path: MF\nError: Loading failed. x"), Some(false));
        assert_eq!(playback("Error: Loading failed. x"), Some(false));
    }

    #[test]
    fn only_the_site_is_shown() {
        assert_eq!(host("https://rr3---sn-4g5e.googlevideo.com/videoplayback?ip=1.2.3.4'").as_deref(), Some("googlevideo.com"));
        assert_eq!(host("http://1.2.3.4:80/x'"), None);
        assert_eq!(host("rtspt://user@host.tv/x'"), None);
    }

    #[test]
    fn launch_switch() {
        let options = |saved: &str, pending: &str| Options { saved: saved.into(), pending: pending.into(), vendor: String::new() };
        assert_eq!(launch(&options(AVPRO, ""), None).state, State::Good);
        assert_eq!((launch(&options("", AVPRO), None).state, launch(&options("", AVPRO), None).fix), (State::Warn, ""));
        assert_eq!((launch(&options("", ""), None).state, launch(&options("", ""), None).fix), (State::Bad, AVPRO));
    }
}
