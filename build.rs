// build.rs
const LISTS: [&str; 4] = ["assets/config/tools.json", "assets/config/games.json", "assets/config/modding.json", "assets/config/themes.json"];

fn main() {
    for file in LISTS {
        println!("cargo:rerun-if-changed={file}");
        let text = std::fs::read_to_string(file).unwrap_or_else(|err| panic!("{file}: {err}"));
        if let Err(err) = serde_json::from_str::<serde_json::Value>(&text) {
            panic!("{file}: {err}");
        }
    }

    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/app-window.slint", config).expect("Slint build failed");
}



