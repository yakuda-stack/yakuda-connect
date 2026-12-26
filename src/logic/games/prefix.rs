use crate::logic::autostart::process_watch;
use crate::logic::games::proton::{self, Proton};
use crate::logic::tools::steam;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const USER: &str = "pfx/drive_c/users/steamuser";

pub struct Prefix {
    dir: PathBuf,
}

impl Prefix {
    pub fn find(appid: &str) -> Option<Prefix> {
        if appid.is_empty() || !appid.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let mut libraries = steam::steamapps_dirs();
        libraries.sort_by_key(|dir| !dir.join(format!("appmanifest_{appid}.acf")).is_file());
        libraries
        .into_iter()
        .map(|library| library.join("compatdata").join(appid))
        .find(|dir| dir.join("pfx").is_dir())
        .map(|dir| Prefix { dir })
    }

    pub fn at(dir: &Path) -> Option<Prefix> {
        dir.join("pfx").is_dir().then(|| Prefix { dir: dir.to_path_buf() })
    }

    pub fn user(&self) -> PathBuf {
        self.dir.join(USER)
    }

    pub fn drive_c(&self) -> PathBuf {
        self.dir.join("pfx/drive_c")
    }

    pub fn registry(&self) -> PathBuf {
        self.dir.join("pfx/user.reg")
    }

    pub fn machine_registry(&self) -> PathBuf {
        self.dir.join("pfx/system.reg")
    }

    pub fn major(&self) -> u32 {
        fs::read_to_string(self.dir.join("version")).map_or(0, |text| proton::major_of(text.lines().next().unwrap_or_default()))
    }

    pub fn is_newer_than(&self, proton: &Proton) -> bool {
        proton.major > 0 && self.major() > proton.major
    }

    pub fn ready(&self) -> bool {
        self.user().is_dir() && self.registry().is_file()
    }

    pub fn delete(self) -> io::Result<()> {
        if !fs::symlink_metadata(&self.dir)?.is_dir() {
            return Err(io::Error::other("not a directory"));
        }
        let trash = self.dir.with_extension("yakuda-delete");
        if trash.exists() {
            fs::remove_dir_all(&trash)?;
        }
        fs::rename(&self.dir, &trash)?;
        fs::remove_dir_all(trash)
    }
}

pub fn game_running(appid: &str) -> bool {
    process_watch::snapshot().contains(&format!("appid={appid}"))
}
