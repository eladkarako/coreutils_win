// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (ToDO) libstdbuf

include!("../../../../winres_build.rs");

fn main() {
    embed_windows_resources();

    // stdbuf.exe is a native Windows binary; it cannot embed and preload a
    // Unix .so. The library it loads is supplied next to the executable.
}
