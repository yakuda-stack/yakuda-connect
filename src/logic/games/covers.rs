use crate::logic::games::{appinfo, my_games, shortcuts};
use crate::logic::system::download;
use crate::logic::tools::steam;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const PORTRAIT: [&str; 3] = ["library_600x900.jpg", "library_600x900_2x.jpg", "library_capsule.jpg"];
const LANDSCAPE: [&str; 3] = ["header.jpg", "library_header.jpg", "library_hero.jpg"];
const GRID_EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];
const SERVER: &str = "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps";
const GUESSES: [&str; 2] = ["library_600x900.jpg", "header.jpg"];
const DOWNLOADS: &str = ".cache/yakuda-connect-rust/covers";
const TIMEOUT: Duration = Duration::from_secs(15);
const MIN_SIZE: usize = 1024;
const MAX_WIDTH: u32 = 400;

pub type Pixels = SharedPixelBuffer<Rgba8Pixel>;

pub fn load(appid: &str) -> Option<Pixels> {
    let path = my_games::own().into_iter().find(|game| game.id == appid).map_or_else(|| find(appid), |game| game.cover)?;
    let mut pixels = Image::load_from_path(&path).ok()?.to_rgba8()?;
    while pixels.width() > MAX_WIDTH && pixels.height() > 1 {
        pixels = half(&pixels);
    }
    Some(pixels)
}

pub fn download(appid: &str) -> bool {
    if shortcuts::is_shortcut(appid) || appid.parse::<u32>().is_err() {
        return false;
    }
    let known = appinfo::cover_paths(&[appid.to_string()].into()).remove(appid).unwrap_or_default();
    let target = downloaded(appid);
    let part = target.with_extension("part");
    if target.parent().is_none_or(|dir| fs::create_dir_all(dir).is_err()) {
        return false;
    }
    let saved = known.iter().map(String::as_str).chain(GUESSES).any(|path| {
        let start = Instant::now();
        download::download_until(&format!("{SERVER}/{appid}/{path}"), &part, &|_| {}, &|| start.elapsed() > TIMEOUT)
        && fs::read(&part).is_ok_and(|data| data.len() >= MIN_SIZE && data.starts_with(&[0xFF, 0xD8]))
        && fs::rename(&part, &target).is_ok()
    });
    let _ = fs::remove_file(part);
    saved
}

fn downloaded(appid: &str) -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(DOWNLOADS).join(format!("{appid}.jpg"))
}

fn find(appid: &str) -> Option<PathBuf> {
    let roots = steam::roots();
    roots
    .iter()
    .find_map(|root| own_cover(root, appid))
    .or_else(|| roots.iter().find_map(|root| cached(root, appid, &PORTRAIT)))
    .or_else(|| roots.iter().find_map(|root| cached(root, appid, &LANDSCAPE)))
    .or_else(|| Some(downloaded(appid)).filter(|path| path.is_file()))
}

fn own_cover(root: &Path, appid: &str) -> Option<PathBuf> {
    fs::read_dir(root.join("userdata")).ok()?.flatten().find_map(|user| {
        let grid = user.path().join("config/grid");
        GRID_EXTENSIONS.iter().map(|ext| grid.join(format!("{appid}p.{ext}"))).find(|path| path.is_file())
    })
}

fn cached(root: &Path, appid: &str, names: &[&str]) -> Option<PathBuf> {
    let cache = root.join("appcache/librarycache");
    let mut dirs = vec![cache.join(appid)];
    if let Ok(entries) = fs::read_dir(&dirs[0]) {
        dirs.extend(entries.flatten().map(|entry| entry.path()).filter(|path| path.is_dir()));
    }
    names.iter().find_map(|name| {
        dirs.iter()
        .map(|dir| dir.join(name))
        .chain([cache.join(format!("{appid}_{name}"))])
        .find(|path| path.is_file())
    })
}

fn half(source: &Pixels) -> Pixels {
    let (width, height) = (source.width() / 2, source.height() / 2);
    let stride = source.width() as usize;
    let old = source.as_slice();
    let mut small = Pixels::new(width, height);
    for (index, pixel) in small.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (index % width as usize * 2, index / width as usize * 2);
        let block = [y * stride + x, y * stride + x + 1, (y + 1) * stride + x, (y + 1) * stride + x + 1];
        let mean = |part: fn(&Rgba8Pixel) -> u8| (block.iter().map(|at| u16::from(part(&old[*at]))).sum::<u16>() / 4) as u8;
        *pixel = Rgba8Pixel::new(mean(|p| p.r), mean(|p| p.g), mean(|p| p.b), mean(|p| p.a));
    }
    small
}
