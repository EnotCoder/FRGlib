//! Embeds `templates/` into the scaffolder.
//!
//! The templates sit at the repository root, next to `src/` and `examples/`.
//! `cargo install` copies only the compiled binary, so the files have to be
//! baked in at build time. Walking the directory here means adding a template
//! does not require editing a second list of files -- just the directory and
//! the one-line description in `src/main.rs`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.join("../..");
    let templates = repo_root.join("templates");
    let root_manifest = repo_root.join("Cargo.toml");

    println!("cargo:rerun-if-changed={}", templates.display());
    println!("cargo:rerun-if-changed={}", root_manifest.display());
    println!("cargo:rerun-if-changed=build.rs");

    let version = package_version(&root_manifest);
    println!("cargo:rustc-env=FRGLIB_VERSION={version}");

    let mut code = String::from("pub static TEMPLATES: &[EmbeddedTemplate] = &[\n");
    let mut dirs = read_dirs(&templates);
    dirs.sort();

    for dir in dirs {
        if !dir.join("Cargo.toml").is_file() {
            continue;
        }

        let name = dir
            .file_name()
            .and_then(|name| name.to_str())
            .expect("template directory name must be valid UTF-8");

        code.push_str("    EmbeddedTemplate {\n");
        code.push_str(&format!("        name: {name:?},\n"));
        code.push_str("        files: &[\n");
        walk(&dir, &dir, &mut code);
        code.push_str("        ],\n");
        code.push_str("    },\n");
    }

    code.push_str("];\n");

    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("templates_generated.rs");
    fs::write(&out, code).expect("write templates_generated.rs");
}

/// Reads the first `version = "..."` of the library manifest.
fn package_version(manifest: &Path) -> String {
    let text = fs::read_to_string(manifest).expect("read library Cargo.toml");
    let mut in_package = false;

    for line in text.lines() {
        let line = line.trim();
        if line == "[package]" {
            in_package = true;
            continue;
        }
        if line.starts_with('[') {
            in_package = false;
        }
        if in_package {
            if let Some(rest) = line.strip_prefix("version") {
                let rest = rest.trim_start();
                if let Some(rest) = rest.strip_prefix('=') {
                    let rest = rest.trim();
                    if let Some(value) = rest.strip_prefix('"') {
                        if let Some(value) = value.split('"').next() {
                            return value.to_string();
                        }
                    }
                }
            }
        }
    }

    panic!("no [package] version in {}", manifest.display());
}

fn read_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return dirs;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            dirs.push(path);
        }
    }

    dirs
}

fn walk(base: &Path, dir: &Path, code: &mut String) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .expect("read template directory")
        .flatten()
        .map(|entry| entry.path())
        .collect();
    entries.sort();

    for path in entries {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();

        if name == "target" || name == ".git" {
            continue;
        }

        if path.is_dir() {
            walk(base, &path, code);
            continue;
        }

        if !path.is_file() {
            continue;
        }

        let relative = path
            .strip_prefix(base)
            .expect("template file under template root")
            .to_string_lossy()
            .replace('\\', "/");
        let absolute = fs::canonicalize(&path).expect("canonicalize template file");

        code.push_str(&format!(
            "            ({relative:?}, include_bytes!({:?}).as_slice()),\n",
            absolute.to_string_lossy()
        ));
    }
}
