// Windows-only, US-English-only locale embedding for uucore.

use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The directory open flags do not exist on Windows: `has_o_path` and
    // `has_o_search` are therefore always false, and only need declaring so
    // that `cfg(has_o_path)` / `cfg(has_o_search)` stay warning-free.
    println!("cargo:rustc-check-cfg=cfg(has_o_path)");
    println!("cargo:rustc-check-cfg=cfg(has_o_search)");
    println!("cargo:rustc-check-cfg=cfg(has_signals)");
    if env::var_os("CARGO_FEATURE_SIGNALS").is_some() {
        println!("cargo:rustc-cfg=has_signals");
    }

    let out_dir = env::var("OUT_DIR")?;
    let mut embedded_file = File::create(
        Path::new(&out_dir).join("embedded_locales.rs"),
    )?;

    writeln!(
        embedded_file,
        "// Generated at compile time - do not edit"
    )?;
    writeln!(
        embedded_file,
        "// Embedded US-English interface strings."
    )?;
    writeln!(embedded_file)?;
    writeln!(
        embedded_file,
        "pub fn get_embedded_locale(key: &str) -> Option<&'static str> {{"
    )?;
    writeln!(embedded_file, "    match key {{")?;

    let root = project_root()?;
    let src_uu = root.join("src/uu");
    if src_uu.is_dir() {
        let mut dirs: Vec<_> = fs::read_dir(&src_uu)?
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .collect();
        dirs.sort_by_key(|entry| entry.file_name());
        for entry in dirs {
            let Some(name) = entry
                .file_name()
                .to_str()
                .map(str::to_owned)
            else {
                continue;
            };
            embed(
                &mut embedded_file,
                &entry.path().join("locales/en-US.ftl"),
                &name,
            )?;
        }
    }

    embed(
        &mut embedded_file,
        &root.join("src/uucore/locales/en-US.ftl"),
        "uucore",
    )?;
    embed(
        &mut embedded_file,
        &root.join("src/uucore/locales/errors/en-US.ftl"),
        "uucore-errors",
    )?;

    writeln!(embedded_file, "        _ => None,")?;
    writeln!(embedded_file, "    }}")?;
    writeln!(embedded_file, "}}")?;
    embedded_file.flush()?;
    Ok(())
}

fn project_root() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR")?;
    let root = Path::new(&manifest_dir)
        .parent()
        .and_then(Path::parent)
        .ok_or("Could not determine project root")?;
    Ok(root.to_path_buf())
}

fn embed(
    embedded_file: &mut File,
    path: &Path,
    component: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let Ok(content) = fs::read_to_string(path) else {
        return Ok(());
    };
    writeln!(
        embedded_file,
        "        {key:?} => Some({content:?}),",
        key = format!("{component}/en-US.ftl"),
    )?;
    println!("cargo:rerun-if-changed={}", path.display());
    Ok(())
}
