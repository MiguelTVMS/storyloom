use std::path::Path;

mod i18n_markup;
mod info_plist;

fn main() {
    let ui = Path::new("../ui");
    let index = ui.join("index.html");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=i18n_markup.rs");
    println!("cargo:rerun-if-changed={}", index.display());
    println!("cargo:rerun-if-changed={}", ui.join("locales").display());
    let markup = std::fs::read_to_string(&index).expect("read ui/index.html");
    for path in ["info_plist.rs", "Info.plist", "tauri.conf.json", "locales"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let mut problems = i18n_markup::markup_problems(ui, &markup);
    problems.extend(info_plist::info_plist_problems(Path::new("."), ui));
    if !problems.is_empty() {
        eprintln!(
            "{} translation problem(s):\n  {}",
            problems.len(),
            problems.join("\n  ")
        );
        std::process::exit(1);
    }
    tauri_build::build()
}
