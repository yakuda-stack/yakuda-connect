use crate::logic::autostart::kill_suggest;
use crate::logic::tools::catalog::{self, Tool};

const APPIMAGE: &str = ".appimage";

pub fn find_tool(cmd: &str) -> Option<&'static Tool> {
    let program = plain(&kill_suggest::program(cmd));
    if program.is_empty() {
        return None;
    }
    catalog::all().find(|tool| {
        is_steam_start(cmd, tool)
        || (!tool.flatpak_id.is_empty() && tool.flatpak_id.to_lowercase() == program)
        || (!tool.start_cmd.trim().is_empty() && plain(&kill_suggest::program(&tool.start_cmd)) == program)
    })
}

pub fn display_name(cmd: &str) -> String {
    if let Some(tool) = find_tool(cmd) {
        return tool.name.clone();
    }
    if let Some(id) = kill_suggest::flatpak(cmd) {
        return id.rsplit('.').next().unwrap_or(&id).to_string();
    }
    let program = kill_suggest::program(cmd);
    if program.to_lowercase().ends_with(APPIMAGE) {
        return program.get(..program.len() - APPIMAGE.len()).unwrap_or(&program).to_string();
    }
    program
}

pub fn same_program(one: &str, other: &str) -> bool {
    if one.trim() == other.trim() {
        return true;
    }
    match (find_tool(one), find_tool(other)) {
        (Some(one), Some(other)) => one.key == other.key,
        (None, None) => {
            let program = plain(&kill_suggest::program(one));
            !program.is_empty() && program == plain(&kill_suggest::program(other)) && kill_suggest::arguments(one) == kill_suggest::arguments(other)
        }
        _ => false,
    }
}

fn plain(name: &str) -> String {
    let lower = name.to_lowercase();
    lower.strip_suffix(APPIMAGE).map(str::to_string).unwrap_or(lower)
}

fn is_steam_start(cmd: &str, tool: &Tool) -> bool {
    !tool.steam_appid.is_empty()
    && cmd
    .split_whitespace()
    .collect::<Vec<_>>()
    .windows(2)
    .any(|pair| pair[0] == "-applaunch" && pair[1] == tool.steam_appid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_program_is_recognised_with_and_without_a_path() {
        assert!(same_program("wayvr", "/usr/bin/wayvr"));
        assert!(same_program("env FOO=1 mytool --a", "/opt/bin/mytool --a"));
        assert!(!same_program("mytool --a", "mytool --b"));
        assert!(!same_program("java -jar A.jar", "java -jar B.jar"));
        assert!(!same_program("wayvr", "vrcx") && !same_program("", "wayvr"));
    }
}
