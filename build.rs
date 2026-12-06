// Turns design/project/tokens.json into the theme table, and embeds the manifest.
use std::{env, fmt::Write, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=design/project/tokens.json");
    println!("cargo:rerun-if-changed=saihai.manifest");
    let dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}\\saihai.manifest");

    // Look for DLLs in System32 only, never beside the exe, which may sit in a downloads folder and run as administrator.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");

    // Opening the window needs none of these, so do not load them at start.
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
    for d in ["wintrust", "crypt32", "version", "iphlpapi", "shell32", "shlwapi"] { println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{d}.dll"); }

    let json: serde_json::Value = serde_json::from_str(&fs::read_to_string("design/project/tokens.json").unwrap()).unwrap();
    let color = &json["color"];
    let themes = color["themes"].as_array().unwrap();
    let first = themes[0]["id"].as_str().unwrap();
    // Only plain hex colours: the scrim is drawn by the app.
    let tokens: Vec<_> = color["tokens"].as_array().unwrap().iter().filter(|t| t["value"][first].as_str().is_some_and(|v| v.starts_with('#'))).collect();
    let ident = |s: &str| s.replace('-', "_");
    let mut o = String::from("#[derive(Debug)]\n#[allow(dead_code)]\npub struct Theme { pub id: &'static str, pub name: &'static str,");
    for t in &tokens { write!(o, " pub {}: u32,", ident(t["name"].as_str().unwrap())).unwrap(); }
    writeln!(o, " }}\npub static THEMES: &[Theme] = &[").unwrap();
    for th in themes {
        let id = th["id"].as_str().unwrap();
        write!(o, "  Theme {{ id: {id:?}, name: {:?},", th["name"].as_str().unwrap()).unwrap();
        for t in &tokens { write!(o, " {}: 0x{},", ident(t["name"].as_str().unwrap()), t["value"][id].as_str().unwrap().trim_start_matches('#')).unwrap(); }
        writeln!(o, " }},").unwrap();
    }
    o.push_str("];\n");
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("themes.rs"), o).unwrap();
}
