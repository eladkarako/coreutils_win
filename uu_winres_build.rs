// Shared build script for the individual coreutils utility packages.
//
// Each `uu_*` package that produces a standalone executable points its
// `package.build` key at this file, so every executable gets the same icon,
// application manifest and version information without duplicating a
// `build.rs` in ~90 directories.

include!("winres_build.rs");

fn main() {
    embed_windows_resources();
}
