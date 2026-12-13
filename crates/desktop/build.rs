use std::{env, fs, path::{Path, PathBuf}, process::Command};

fn main() {
    // Cargo only takes three-part versions, so a fourth part is written as build
    // metadata ("0.9.2+1"); the app shows and compares it as "0.9.2.1".
    let version = std::env::var("CARGO_PKG_VERSION").unwrap().replace('+', ".");
    println!("cargo:rustc-env=TELINHA_VERSION={version}");
    worker(&version);
    tauri_build::build()
}

fn sources(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir).unwrap_or_else(|_| panic!("missing {}", dir.display())).filter_map(|entry| Some(entry.ok()?.path())).filter(|path| path.extension().is_some_and(|e| e == extension)).collect();
    files.sort();
    files
}

fn worker(version: &str) {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../cloudflare/worker");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed={}", root.join("src").display());
    println!("cargo:rerun-if-changed={}", root.join("migrations").display());
    let scripts = sources(&root.join("src"), "ts");
    let migrations = sources(&root.join("migrations"), "sql");
    let mut hash = 0xcbf29ce484222325u64;
    for path in scripts.iter().chain(&migrations) {
        for byte in fs::read(path).unwrap().into_iter().filter(|byte| *byte != b'\r') {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    let build = format!("{hash:016x}");
    println!("cargo:rustc-env=TELINHA_WORKER_BUILD={build}");
    let tool = root.join("node_modules/esbuild/bin/esbuild");
    let mut esbuild = if fs::read(&tool).is_ok_and(|bytes| bytes.starts_with(b"#!")) { Command::new("node") } else { Command::new(&tool) };
    if esbuild.get_program() == "node" {
        esbuild.arg(&tool);
    }
    let bundled = esbuild
        .arg(root.join("src/index.ts"))
        .args(["--bundle", "--format=esm", "--target=es2022", "--log-level=warning", "--minify"])
        .arg(format!("--define:TELINHA_BUILD=\"{build}\""))
        .arg(format!("--define:TELINHA_VERSION=\"{version}\""))
        .arg(format!("--outfile={}", out.join("worker.js").display()))
        .status();
    if !bundled.is_ok_and(|status| status.success()) {
        panic!("could not bundle the Worker: install Node.js and run `npm install` in cloudflare/worker");
    }
    let list: String = migrations.iter().map(|path| format!("({:?}, include_str!({:?})),", path.file_name().unwrap().to_string_lossy(), path.canonicalize().unwrap())).collect();
    fs::write(out.join("migrations.rs"), format!("&[{list}]")).unwrap();
}
