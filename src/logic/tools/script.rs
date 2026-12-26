use crate::logic::system::i18n;
use crate::logic::system::shell::{self, find_in_path, quote};
use crate::logic::tools::catalog::Tool;
use crate::logic::tools::status;
use std::fs;
use std::io;
use std::path::PathBuf;

const SCRIPT_NAME: &str = "install.sh";
const MARKER_FILE: &str = ".installed-by-script";
const DEFAULT_UNINSTALL: &str = "uninstall";

pub fn available(tool: &Tool) -> bool {
    tool.has_method("script")
    && !tool.script_url.is_empty()
    && find_in_path("curl")
    && find_in_path("bash")
}

pub fn installed(tool: &Tool) -> bool {
    tool.has_method("script") && marker(tool).is_file() && status::binary(tool).is_some()
}

pub fn install(tool: &Tool) -> Result<(), String> {
    run(tool, false)
}

pub fn uninstall(tool: &Tool) -> Result<(), String> {
    run(tool, true)?;
    if !marker(tool).exists() {
        let _ = fs::remove_dir_all(status::tool_dir(tool));
    }
    Ok(())
}

pub fn mark(tool: &Tool) -> io::Result<()> {
    fs::create_dir_all(status::tool_dir(tool))?;
    fs::write(marker(tool), "")
}

fn marker(tool: &Tool) -> PathBuf {
    status::tool_dir(tool).join(MARKER_FILE)
}

fn run(tool: &Tool, uninstall: bool) -> Result<(), String> {
    if !shell::terminal_available() {
        return Err(i18n::tr("tools_no_terminal"));
    }
    let root = status::tool_dir(tool);
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let script = root.join(SCRIPT_NAME);
    fs::write(&script, build_script(tool, uninstall)).map_err(|e| e.to_string())?;
    shell::run_in_terminal(&format!("bash {}", quote(&script.display().to_string())));
    Ok(())
}

fn build_script(tool: &Tool, uninstall: bool) -> String {
    let args = if !uninstall {
        String::new()
    } else if tool.script_uninstall_args.is_empty() {
        format!(" -s -- {DEFAULT_UNINSTALL}")
    } else {
        format!(" -s -- {}", tool.script_uninstall_args)
    };
    let marker = quote(&marker(tool).display().to_string());
    let after = if uninstall { format!("rm -f {marker}") } else { format!("touch {marker}") };
    let headline = quote(&format!("==> {}: curl -fsSL {} | bash{args}", tool.name, tool.script_url));
    format!(
        "set -o pipefail\necho {headline}\necho\ncurl -fsSL {} | bash{args} && {after}\n",
        quote(&tool.script_url)
    )
}
