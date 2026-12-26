pub mod build;
pub mod foreign;
pub mod layer;
pub mod prebuilt;
pub mod sources;
pub mod steam_flatpak;

use crate::logic::system::i18n;

pub fn ready() -> bool {
    build::ready() && layer::enabled()
}

pub fn install(report: &dyn Fn(String)) -> Result<(), String> {
    if !build::ready() {
        if let Err(err) = prebuilt::install(report) {
            report(prebuilt::fallback_text(&err));
            build::run()?;
        }
        layer::stop_service();
    }
    layer::enable().map_err(|err| i18n::tr("xrbinder_enable_failed").replace("{err}", &err.to_string()))
}

pub fn update(report: &dyn Fn(String)) -> Result<(), String> {
    prebuilt::install(report)?;
    layer::stop_service();
    layer::enable().map_err(|err| i18n::tr("xrbinder_enable_failed").replace("{err}", &err.to_string()))
}

pub fn rebuild() -> Result<(), String> {
    build::run()?;
    layer::stop_service();
    layer::enable().map_err(|err| i18n::tr("xrbinder_enable_failed").replace("{err}", &err.to_string()))
}

pub fn remove() -> Result<(), String> {
    layer::disable();
    build::delete().map_err(|err| err.to_string())
}
