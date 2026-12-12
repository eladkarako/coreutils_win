// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (features) extendedbigdecimal logind

// features ~ feature-gated modules (core/bundler file)

#[cfg(feature = "backup-control")]
pub mod backup_control;

#[cfg(feature = "benchmark")]
pub mod benchmark;

#[cfg(feature = "buf-copy")]
pub mod buf_copy;

pub mod char_width;

// The base-N codec is only reachable through `encoding` (base32, base64,
// basenc) and `sum` (cksum's base64 digests), so it follows their features.
#[cfg(any(feature = "encoding", feature = "sum"))]
pub mod codec;

#[cfg(feature = "checksum")]
pub mod checksum;

#[cfg(feature = "colors")]
pub mod colors;

#[cfg(feature = "diagnostics")]
pub mod diagnostics;
// Without the feature, a no-op stand-in keeps the API — and its callers —
// compiling; they all fall back to their plain one-line messages.
#[cfg(not(feature = "diagnostics"))]
#[path = "features/diagnostics_stub.rs"]
pub mod diagnostics;
// The part of the diagnostics that is not a no-op without the feature: both
// `diagnostics` above re-export it rather than each carrying a copy.
mod diagnostics_boundary;

#[cfg(feature = "encoding")]
pub mod encoding;

#[cfg(feature = "extendedbigdecimal")]
pub mod extendedbigdecimal;

#[cfg(feature = "fast-inc")]
pub mod fast_inc;

#[cfg(feature = "format")]
pub mod format;

#[cfg(feature = "fs")]
pub mod fs;

#[cfg(feature = "fsext")]
pub mod fsext;

#[cfg(feature = "i18n-common")]
pub mod i18n;

#[cfg(feature = "lines")]
pub mod lines;

#[cfg(feature = "numeric-str-cmp")]
pub mod numeric_str_cmp;

#[cfg(any(
    feature = "parser",
    feature = "parser-num",
    feature = "parser-size",
    feature = "parser-glob"
))]
pub mod parser;

#[cfg(feature = "quoting-style")]
pub mod quoting_style;

#[cfg(feature = "ranges")]
pub mod ranges;

#[cfg(feature = "ringbuffer")]
pub mod ringbuffer;

#[cfg(feature = "sum")]
pub mod sum;

#[cfg(feature = "time")]
pub mod time;

#[cfg(feature = "update-control")]
pub mod update_control;

#[cfg(feature = "uptime")]
pub mod uptime;

#[cfg(feature = "version-cmp")]
pub mod version_cmp;

#[cfg(feature = "zeroed-alloc")]
pub mod zeroed_alloc;

#[cfg(feature = "process")]
pub mod process;

#[cfg(feature = "hardware")]
pub mod hardware;

#[cfg(has_signals)]
pub mod signals;

// ** windows-only
#[cfg(all(windows, feature = "wide"))]
pub mod wide;
