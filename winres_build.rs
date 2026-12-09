// Shared Windows resource embedding for every executable package.
//
// Each package that produces an executable includes this file from its own
// `build.rs` (most do so indirectly through `uu_winres_build.rs`). The icon and
// application manifest live once at the workspace root so all seven projects
// use the same branding.
//
// Resources are attached with `cargo:rustc-link-arg-bin`, which only affects
// the named binary of the current package. Using a plain `cargo:rustc-link-lib`
// would leak the resource into every dependent executable and produce duplicate
// VERSION resources (CVT1100).
//
// Version, description and author information are read from the `CARGO_PKG_*`
// environment variables that Cargo provides to build scripts. Those values are
// already resolved for workspace inheritance, so this file does not need to
// parse `Cargo.toml` for metadata.

// Imports are local to each function: several packages `include!` this file
// into a `build.rs` that already imports the same names at module scope.
/// Embeds resources for every binary declared by the current package.
pub fn embed_windows_resources() {
    for name in binary_names() {
        embed_windows_resources_for(&name);
    }
}

/// Embeds resources using an explicit executable name, for packages whose
/// binary name differs from the package name.
pub fn embed_windows_resources_for(name: &str) {
    use std::env;
    use std::fs;
    use std::path::PathBuf;

    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set"));
    let root = workspace_root(&manifest_dir);
    let icon = root.join("resources").join("logos").join("app.ico");
    let manifest = root.join("resources").join("app.manifest");
    let version_file = root.join("version.txt");

    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rerun-if-changed={}", version_file.display());

    let version = fs::read_to_string(&version_file)
        .map(|stamped| stamped.trim().to_string())
        .ok()
        .filter(|stamped| !stamped.is_empty())
        .unwrap_or_else(|| env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string()));

    let description = env::var("CARGO_PKG_DESCRIPTION").unwrap_or_default();
    let repository = env::var("CARGO_PKG_REPOSITORY").unwrap_or_default();
    let author = env::var("CARGO_PKG_AUTHORS")
        .ok()
        .and_then(|authors| authors.split(':').next().map(str::to_owned))
        .filter(|author| !author.trim().is_empty())
        .unwrap_or_else(|| "Unknown".to_string());

    let (major, minor, patch, release) = parse_version(&version);
    let version_string = format!("{major}.{minor}.{patch}.{release}");

    let mut rc = String::new();
    rc.push_str("#pragma code_page(65001)\n");
    rc.push_str("1 VERSIONINFO\n");
    rc.push_str(&format!(
        "FILEVERSION {major}, {minor}, {patch}, {release}\n"
    ));
    rc.push_str(&format!(
        "PRODUCTVERSION {major}, {minor}, {patch}, {release}\n"
    ));
    rc.push_str("FILEFLAGSMASK 0x3f\n");
    rc.push_str("FILEFLAGS 0x0\n");
    rc.push_str("FILEOS 0x40004\n");
    rc.push_str("FILETYPE 0x1\n");
    rc.push_str("FILESUBTYPE 0x0\n");
    rc.push_str("{\n");
    rc.push_str("BLOCK \"StringFileInfo\"\n");
    rc.push_str("{\n");
    rc.push_str("BLOCK \"040904b0\"\n");
    rc.push_str("{\n");
    for (key, value) in [
        ("Comments", repository.as_str()),
        ("FileDescription", description.as_str()),
        ("CompanyName", author.as_str()),
        ("LegalCopyright", &format!("{repository}/LICENSE")),
        ("ProductName", name),
        ("InternalName", &format!("{name}.exe")),
        ("OriginalFilename", &format!("{name}.exe")),
        ("FileVersion", version_string.as_str()),
        ("ProductVersion", version_string.as_str()),
    ] {
        if !value.is_empty() {
            rc.push_str(&format!(
                "VALUE \"{}\", \"{}\"\n",
                rc_escape(key),
                rc_escape(value)
            ));
        }
    }
    rc.push_str("}\n");
    rc.push_str("}\n");
    rc.push_str("BLOCK \"VarFileInfo\" {\n");
    rc.push_str("VALUE \"Translation\", 0x409, 0x04b0\n");
    rc.push_str("}\n");
    rc.push_str("}\n");
    rc.push_str(&format!("1 ICON \"{}\"\n", rc_escape(&icon.to_string_lossy())));
    rc.push_str(&format!(
        "1 24 \"{}\"\n",
        rc_escape(&manifest.to_string_lossy())
    ));

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let rc_path = out_dir.join(format!("{name}.rc"));
    fs::write(&rc_path, rc).expect("Failed to write Windows resource script");

    embed_resource::compile_for(&rc_path, std::iter::once(name), embed_resource::NONE)
        .manifest_required()
        .expect("Failed to compile Windows resources");
}

/// Walks up from `start` until a `Cargo.toml` containing `[workspace]` is
/// found, so resources can be shared by every member package.
// The qualification is required: this file is `include!`d into build scripts
// that may or may not import `Path` themselves, and a top-level import here
// would collide with theirs.
#[allow(unused_qualifications)]
fn workspace_root(start: &std::path::Path) -> std::path::PathBuf {
    use std::fs;
    for dir in start.ancestors() {
        let candidate = dir.join("Cargo.toml");
        if let Ok(text) = fs::read_to_string(&candidate)
            && text.contains("[workspace]")
        {
            return dir.to_path_buf();
        }
    }
    start.to_path_buf()
}

/// Returns the names of the `[[bin]]` targets declared by the current package.
fn binary_names() -> Vec<String> {
    use std::env;
    use std::fs;
    use std::path::PathBuf;

    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set"));
    let manifest = fs::read_to_string(manifest_dir.join("Cargo.toml")).unwrap_or_default();

    let mut names = Vec::new();
    let mut in_bin = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line == "[[bin]]" {
            in_bin = true;
            continue;
        }
        if line.starts_with('[') {
            in_bin = false;
            continue;
        }
        if in_bin
            && let Some(rest) = line.strip_prefix("name")
        {
            let rest = rest.trim_start();
            if let Some(value) = rest.strip_prefix('=')
                && let Some(value) = value.trim().strip_prefix('"')
                && let Some(value) = value.split('"').next()
            {
                names.push(value.to_string());
            }
        }
    }
    names
}

fn parse_version(version: &str) -> (u64, u64, u64, u64) {
    let mut parts = version.split('.').map(|part| part.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

/// Escapes a string for use inside a quoted resource-script string.
fn rc_escape(string: &str) -> String {
    let mut escaped = String::new();
    for chr in string.chars() {
        match chr {
            '"' => escaped.push_str("\"\""),
            '\'' => escaped.push_str("\\'"),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\t' => escaped.push_str("\\t"),
            '\r' => escaped.push_str("\\r"),
            _ => escaped.push(chr),
        }
    }
    escaped
}
