use std::path::{Path, PathBuf};
use std::process::Command;

mod i18n_catalog;
mod i18n_validate;

fn main() {
    println!("cargo:rerun-if-changed=src/transcribe.swift");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=i18n_catalog.rs");
    println!("cargo:rerun-if-changed=i18n_validate.rs");
    let ui = Path::new("../../ui");
    for folder in ["locales", "help", "reference"] {
        println!("cargo:rerun-if-changed={}", ui.join(folder).display());
    }
    let problems = i18n_validate::validate(ui);
    if !problems.is_empty() {
        eprintln!("{}", i18n_validate::summary(&problems));
        std::process::exit(1);
    }
    let links = "src/link-catalog.json";
    println!("cargo:rerun-if-changed={links}");
    let catalog = i18n_catalog::link_keys(Path::new(links))
        .and_then(|keys| i18n_catalog::generate(&ui.join("locales"), &keys))
        .unwrap_or_else(|err| panic!("{err}"));
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    std::fs::write(out_dir.join("i18n.rs"), catalog).expect("write generated i18n catalog");
    let help = i18n_catalog::generate_help(ui).unwrap_or_else(|err| panic!("{err}"));
    std::fs::write(out_dir.join("help.rs"), help).expect("write generated help pages");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("transcribe");
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86_64") => "x86_64",
        _ => "",
    };
    let built = !arch.is_empty()
        && Command::new("swiftc")
            .args(["-O", "-target", &format!("{arch}-apple-macos13.0"), "-o"])
            .arg(&out)
            .arg("src/transcribe.swift")
            .status()
            .is_ok_and(|status| status.success());
    if !built {
        // Without a bundled helper the app still tries to build one when it is needed.
        let _ = std::fs::write(&out, b"");
    }
}
