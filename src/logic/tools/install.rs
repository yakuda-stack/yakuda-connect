use crate::logic::install::{self, Action, PackageHelper};
use crate::logic::system::log;
use crate::logic::system::shell::{self, find_in_path};
use crate::logic::tools::{appimage, archive, cargo, external, native, script, source, steam};
use crate::logic::tools::native::Kind;
use crate::logic::tools::catalog::Tool;
use crate::logic::tools::status::{self, Source};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Native(Kind),
    AppImage,
    Tarball,
    Cargo,
    Built,
    Script,
    Steam,
    Aur(PackageHelper),
    Flatpak,
}

pub enum Job {
    Terminal(String),
    NativeInstall(Kind),
    NativeRemove,
    AppImageInstall,
    AppImageRemove,
    ExternalUpdate(PathBuf),
    TarballInstall,
    TarballRemove,
    CargoInstall,
    CargoRemove,
    SourceInstall,
    SourceRemove,
    ScriptInstall,
    ScriptRemove,
    SteamInstall,
    SteamRemove,
}

impl Method {
    pub fn label(&self) -> &'static str {
        match self {
            Method::Native(kind) => kind.label(),
            Method::AppImage => "AppImage",
            Method::Tarball => "tar.gz",
            Method::Cargo => "cargo",
            Method::Built => "source",
            Method::Script => "curl",
            Method::Steam => "Steam",
            Method::Aur(helper) => helper.name(),
            Method::Flatpak => "Flatpak",
        }
    }
}

pub fn methods(tool: &Tool) -> Vec<Method> {
    let mut list = Vec::new();
    for kind in [Kind::Rpm, Kind::Deb, Kind::Pacman] {
        if native::available(tool, kind) {
            list.push(Method::Native(kind));
        }
    }
    if appimage::available(tool) {
        list.push(Method::AppImage);
    }
    if archive::available(tool) {
        list.push(Method::Tarball);
    }
    if tool.has_method("aur") && !tool.pkg.is_empty() {
        list.extend(
            install::available_helpers()
            .into_iter()
            .filter(PackageHelper::is_aur)
            .map(Method::Aur),
        );
    }
    if cargo::available(tool) {
        list.push(Method::Cargo);
    }
    if source::available(tool) {
        list.push(Method::Built);
    }
    if script::available(tool) {
        list.push(Method::Script);
    }
    if steam::available(tool) {
        list.push(Method::Steam);
    }
    if tool.has_method("flatpak") && !tool.flatpak_id.is_empty() && find_in_path("flatpak") {
        list.push(Method::Flatpak);
    }
    list
}

pub fn install_job(tool: &Tool, method: Method) -> Option<Job> {
    match method {
        Method::Native(kind) => Some(Job::NativeInstall(kind)),
        Method::AppImage => Some(Job::AppImageInstall),
        Method::Tarball => Some(Job::TarballInstall),
        Method::Cargo => Some(Job::CargoInstall),
        Method::Built => Some(Job::SourceInstall),
        Method::Script => Some(Job::ScriptInstall),
        Method::Steam => Some(Job::SteamInstall),
        Method::Aur(helper) => install::command_for(helper, Action::Install, &[&tool.pkg]).map(Job::Terminal),
        Method::Flatpak => install::command_for(PackageHelper::Flatpak, Action::Install, &[&tool.flatpak_id]).map(Job::Terminal),
    }
}

pub fn update_job(tool: &Tool, source: &Source) -> Option<Job> {
    match source {
        Source::Native(kind, _) => Some(Job::NativeInstall(*kind)),
        Source::AppImage(_) => Some(Job::AppImageInstall),
        Source::External(path) => Some(Job::ExternalUpdate(path.clone())),
        Source::Tarball(_) => Some(Job::TarballInstall),
        Source::Cargo(_) if archive::available(tool) => Some(Job::TarballInstall),
        Source::Cargo(_) => Some(Job::CargoInstall),
        Source::Built(_) => Some(Job::SourceInstall),
        Source::Aur(_) => install::available_helpers()
        .into_iter()
        .find(PackageHelper::is_aur)
        .and_then(|helper| install::command_for(helper, Action::Update, &[&tool.pkg]))
        .map(Job::Terminal),
        Source::Flatpak => install::command_for(PackageHelper::Flatpak, Action::Update, &[&tool.flatpak_id]).map(Job::Terminal),
        _ => None,
    }
}

pub fn aur_update_job(tools: &[&Tool]) -> Option<Job> {
    let packages: Vec<&str> = tools.iter().map(|tool| tool.pkg.as_str()).collect();
    install::available_helpers()
    .into_iter()
    .find(PackageHelper::is_aur)
    .and_then(|helper| install::command_for(helper, Action::Update, &packages))
    .map(Job::Terminal)
}

pub fn flatpak_update_job(tools: &[&Tool]) -> Option<Job> {
    let ids: Vec<&str> = tools.iter().map(|tool| tool.flatpak_id.as_str()).collect();
    install::command_for(PackageHelper::Flatpak, Action::Update, &ids).map(Job::Terminal)
}

pub fn remove_job(tool: &Tool, source: &Source) -> Option<Job> {
    match source {
        Source::Native(..) => Some(Job::NativeRemove),
        Source::AppImage(_) => Some(Job::AppImageRemove),
        Source::Tarball(_) => Some(Job::TarballRemove),
        Source::Cargo(_) => Some(Job::CargoRemove),
        Source::Built(_) => Some(Job::SourceRemove),
        Source::Script => Some(Job::ScriptRemove),
        Source::Steam => Some(Job::SteamRemove),
        Source::Aur(_) => Some(Job::Terminal(aur_remove(&tool.pkg))),
        Source::Flatpak => install::command_for(PackageHelper::Flatpak, Action::Remove, &[&tool.flatpak_id]).map(Job::Terminal),
        _ => None,
    }
}

pub fn remove_any(tool: &Tool, source: &Source) -> Option<Job> {
    if *source != Source::Path {
        return remove_job(tool, source);
    }
    let path = status::binary(tool)?;
    let owner = shell::run("pacman", &["-Qqo", &path.to_string_lossy()]);
    owner.split_whitespace().next().map(|pkg| Job::Terminal(aur_remove(pkg)))
}

pub fn run(job: Job, tool: &Tool, report: &dyn Fn(String)) -> Result<(), String> {
    log::info(format!("Tool {}: job started", tool.key));
    let result = run_job(job, tool, report);
    match &result {
        Ok(()) => log::info(format!("Tool {}: job finished", tool.key)),
        Err(err) => log::warn(format!("Tool {}: {err}", tool.key)),
    }
    result
}

fn run_job(job: Job, tool: &Tool, report: &dyn Fn(String)) -> Result<(), String> {
    match job {
        Job::Terminal(command) => {
            shell::run_in_terminal(&command);
            Ok(())
        }
        Job::NativeInstall(kind) => native::install(tool, kind, report),
        Job::NativeRemove => native::uninstall(tool),
        Job::AppImageInstall => appimage::install(tool, report),
        Job::AppImageRemove => appimage::uninstall(tool),
        Job::ExternalUpdate(path) => external::install(tool, &path, report),
        Job::TarballInstall => archive::install(tool, report),
        Job::TarballRemove => archive::uninstall(tool),
        Job::CargoInstall => cargo::install(tool),
        Job::CargoRemove => cargo::uninstall(tool),
        Job::SourceInstall => source::install(tool),
        Job::SourceRemove => source::uninstall(tool),
        Job::ScriptInstall => script::install(tool),
        Job::ScriptRemove => script::uninstall(tool),
        Job::SteamInstall => steam::install(tool),
        Job::SteamRemove => steam::uninstall(tool),
    }
}

fn aur_remove(pkg: &str) -> String {
    install::available_helpers()
    .into_iter()
    .find(PackageHelper::is_aur)
    .and_then(|helper| install::command_for(helper, Action::Remove, &[pkg]))
    .unwrap_or_else(|| format!("sudo pacman -Rns {pkg}"))
}
