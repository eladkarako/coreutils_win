// This file is part of the uutils tar package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

include!("../winres_build.rs");

pub fn main() {
    embed_windows_resources_for("tar");
}
