use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn find_webview2_loader_dll(dir: &Path, arch_folder: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let candidate = path.join("out").join(arch_folder).join("WebView2Loader.dll");
            if candidate.is_file() {
                return Some(candidate);
            }
            if let Some(found) = find_webview2_loader_dll(&path, arch_folder, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let Ok(out_dir) = env::var("OUT_DIR") else {
        return;
    };
    let arch_folder = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86") => "x86",
        Ok("aarch64") => "arm64",
        _ => "x64",
    };

    let out_path = PathBuf::from(&out_dir);
    let Some(build_dir) = out_path
        .ancestors()
        .find(|p| p.file_name().and_then(|n| n.to_str()) == Some("build"))
    else {
        return;
    };
    let Some(profile_dir) = build_dir.parent() else {
        return;
    };

    let dest_dll = profile_dir.join("WebView2Loader.dll");
    if dest_dll.is_file() {
        return;
    }

    if let Some(src_dll) = find_webview2_loader_dll(build_dir, arch_folder, 3) {
        let _ = fs::copy(src_dll, dest_dll);
    }
}
