// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore charsets euctw

//! Locale detection for time format preferences

use std::borrow::Cow;

/// Format used when the locale does not provide a date/time format.
const POSIX_DEFAULT_FORMAT: &[u8] = b"%a %b %e %X %Z %Y";

/// The specifiers that expand to a locale format, and their C locale formats.
const LOCALE_FORMAT_SPECIFIERS: [&str; 4] = ["x", "X", "r", "c"];
const POSIX_LOCALE_FORMATS: [&str; 4] = [
    "%m/%d/%y",
    "%H:%M:%S",
    "%I:%M:%S %p",
    "%a %b %e %H:%M:%S %Y",
];
const POSIX_AMPM_MARKERS: [&str; 2] = ["AM", "PM"];

// Windows has no `nl_langinfo`, so the C locale formats above are the only
// ones available. `_DATE_FMT` is a glibc extension and `D_T_FMT` has no
// timezone, which `date` must print, so the POSIX default format is used.

/// Returns the locale's format for `%x`, `%X`, `%r` or `%c`, given the specifier
/// without `%`, and `None` for any other specifier.
pub fn get_locale_format(specifier: &str) -> Option<&'static str> {
    let index = LOCALE_FORMAT_SPECIFIERS
        .iter()
        .position(|known| *known == specifier)?;
    Some(POSIX_LOCALE_FORMATS[index])
}

/// Returns the locale's AM or PM marker for `%p`, lowercased for `%P`, given
/// the specifier without `%`, and `None` for any other specifier.
pub fn get_locale_ampm_marker(
    specifier: &str,
    is_pm: bool,
) -> Option<Cow<'static, str>> {
    let lowercase = match specifier {
        "p" => false,
        "P" => true,
        _ => return None,
    };
    let marker = POSIX_AMPM_MARKERS[usize::from(is_pm)];
    Some(if lowercase {
        Cow::Owned(marker.to_lowercase())
    } else {
        Cow::Borrowed(marker)
    })
}

/// Returns the default date format string for the current locale.
///
/// Windows does not expose `nl_langinfo`, so this is always the POSIX format.
pub fn get_locale_default_format() -> &'static [u8] {
    POSIX_DEFAULT_FORMAT
}

#[cfg(test)]
mod tests {
    use super::POSIX_DEFAULT_FORMAT;

    /// `date` with no format has to print the timezone, so the fallback used
    /// wherever the locale offers no date format must carry %Z.
    #[test]
    fn test_posix_default_format_has_timezone() {
        assert!(
            POSIX_DEFAULT_FORMAT
                .windows(2)
                .any(|pair| pair == b"%Z")
        );
    }

    /// Windows gets the POSIX format, not `D_T_FMT`, which would drop the
    /// timezone.
    #[test]
    fn test_default_format_without_date_fmt() {
        assert_eq!(
            super::get_locale_default_format(),
            POSIX_DEFAULT_FORMAT
        );
    }
}
