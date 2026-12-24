// Turns design/project/tokens.json into the theme table, and embeds the manifest, the icon and the version.
use std::{env, fmt::Write, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=design/project/tokens.json");
    println!("cargo:rerun-if-changed=zakki.manifest");
    let dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}\\zakki.manifest");

    println!("cargo:rerun-if-changed=zakki.ico");
    let res = Path::new(&env::var("OUT_DIR").unwrap()).join("zakki.res");
    fs::write(&res, resources(&fs::read("zakki.ico").unwrap())).unwrap();
    println!("cargo:rustc-link-arg-bins={}", res.display());

    // Look for DLLs in System32 only, never beside the exe, which may sit in a downloads folder and run as administrator.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");

    // Opening the window needs none of these, so do not load them at start.
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
    println!("cargo:rustc-link-arg-bins=/IGNORE:4199"); // the tests leave some of them out
    for d in ["shell32", "ole32", "oleaut32", "comdlg32", "bcrypt", "winspool", "dwrite", "imm32", "dwmapi"] { println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{d}.dll"); }

    // A clean Windows has no VCRUNTIME140.dll. RUSTFLAGS in the environment replaces .cargo/config.toml, so check.
    if !env::var("CARGO_CFG_TARGET_FEATURE").unwrap_or_default().split(',').any(|f| f == "crt-static") { panic!("build with -C target-feature=+crt-static, as .cargo/config.toml does"); }

    let json: serde_json::Value = serde_json::from_str(&fs::read_to_string("design/project/tokens.json").unwrap()).unwrap();
    let color = &json["color"];
    let themes = color["themes"].as_array().unwrap();
    let first = themes[0]["id"].as_str().unwrap();
    // Only plain hex colours: the scrim is drawn by the app.
    let tokens: Vec<_> = color["tokens"].as_array().unwrap().iter().filter(|t| t["value"][first].as_str().is_some_and(|v| v.starts_with('#'))).collect();
    let ident = |s: &str| if s == "match" { "matched".into() } else { s.replace('-', "_") };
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
    words();
}

/// Every text of `lang/*.json`: the keys in order, and each language's texts in the same order. An empty one is missing.
fn words() {
    println!("cargo:rerun-if-changed=lang");
    let all: Vec<(&str, serde_json::Map<String, serde_json::Value>)> = ["en", "de", "es", "ru", "zh", "ja", "ko"].iter().map(|l| (*l, serde_json::from_str(&fs::read_to_string(format!("lang/{l}.json")).unwrap()).unwrap_or_else(|e| panic!("lang/{l}.json: {e}")))).collect();
    let mut keys: Vec<&str> = all.iter().flat_map(|l| l.1.keys().map(|k| k.as_str())).collect();
    keys.sort_unstable();
    keys.dedup();
    let out = |name: &str, s: String| fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join(name), s).unwrap();
    for (l, t) in &all {
        let text = |k: &&str| match t.get(*k) { Some(serde_json::Value::String(s)) => s.clone(), Some(serde_json::Value::Array(a)) => a.iter().map(|f| f.as_str().unwrap()).collect::<Vec<_>>().join("\u{1}"), _ => String::new() };
        out(&format!("words.{l}"), keys.iter().map(text).collect::<Vec<_>>().join("\0"));
    }
    out("words.keys", keys.join("\0"));
}

fn pad(b: &mut Vec<u8>) { while b.len() % 4 != 0 { b.push(0); } }
/// One resource, as rc.exe would write it: a numbered type and name, in US English.
fn resource(out: &mut Vec<u8>, ty: u16, id: u16, data: &[u8]) {
    for v in [data.len() as u32, 32, 0xffff | (ty as u32) << 16, 0xffff | (id as u32) << 16, 0, 0x0409_0000, 0, 0] { out.extend(v.to_le_bytes()); }
    out.extend(data);
    pad(out);
}
/// The icon's pictures, the list that names them, and the version. Writing them here saves needing rc.exe.
fn resources(ico: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    resource(&mut out, 0, 0, &[]);
    let mut group = ico[..6].to_vec();
    for i in 0..u16::from_le_bytes([ico[4], ico[5]]) {
        let e = &ico[6 + i as usize * 16..][..16];
        let n = |i: usize| u32::from_le_bytes(e[i..i + 4].try_into().unwrap()) as usize;
        resource(&mut out, 3, i + 1, &ico[n(12)..n(12) + n(8)]);
        group.extend(&e[..12]);
        group.extend((i + 1).to_le_bytes());
    }
    resource(&mut out, 14, 1, &group);
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let v: Vec<u32> = version.split('.').map(|n| n.parse().unwrap()).collect();
    let (hi, lo) = (v[0] << 16 | v[1], v[2] << 16);
    let fixed: Vec<u8> = [0xfeef_04bd, 0x10000, hi, lo, hi, lo, 0x3f, 0, 0x40004, 1, 0, 0, 0].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
    let text = |k: &str, s: &str| node(k, 1, s.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect(), &[]);
    let strings = [text("CompanyName", "invictus-1"), text("FileDescription", "Zakki"), text("FileVersion", &version), text("LegalCopyright", "© 2026 invictus-1. GPLv3 with additional terms"), text("OriginalFilename", "zakki.exe"), text("ProductName", "Zakki"), text("ProductVersion", &version)];
    let table = node("StringFileInfo", 1, vec![], &[node("040904b0", 1, vec![], &strings)]);
    let lang = node("VarFileInfo", 1, vec![], &[node("Translation", 0, vec![0x09, 0x04, 0xb0, 0x04], &[])]);
    resource(&mut out, 16, 1, &node("VS_VERSION_INFO", 0, fixed, &[table, lang]));
    out
}
/// One node of a version resource. Text lengths count characters, others bytes.
fn node(key: &str, text: u16, value: Vec<u8>, kids: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0; 6];
    b.extend(key.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()));
    pad(&mut b);
    b.extend(&value);
    for k in kids { pad(&mut b); b.extend(k); }
    let (all, len) = (b.len() as u16, value.len() as u16 / if text == 1 { 2 } else { 1 });
    b[..2].copy_from_slice(&all.to_le_bytes());
    b[2..4].copy_from_slice(&len.to_le_bytes());
    b[4..6].copy_from_slice(&text.to_le_bytes());
    b
}
