use std::collections::HashMap;

fn file_path() -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    format!("{}/.config/yakuda-connect-rust/settings.json", home)
}

fn read() -> HashMap<String, String> {
    std::fs::read_to_string(file_path())
    .ok()
    .and_then(|text| serde_json::from_str(&text).ok())
    .unwrap_or_default()
}

pub fn get(key: &str) -> Option<String> {
    read().get(key).cloned()
}

pub fn set(key: &str, value: &str) {
    let mut map = read();
    map.insert(key.to_string(), value.to_string());

    let path = file_path();
    if let Some(dir) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(&map) {
        let _ = std::fs::write(path, text);
    }
}
