// US-English interface string lookup for uucore.
//
// All strings are embedded at build time, so a utility executable has no
// outside locale files and no dependency on the system language settings.

use crate::error::UError;

use fluent::{FluentArgs, FluentBundle, FluentResource};
use fluent_syntax::parser::ParserError;

use std::cell::RefCell;
use std::sync::OnceLock;

#[derive(Debug, thiserror::Error)]
pub enum LocalizationError {
    #[error("Parse-locale error: {0}")]
    ParseLocale(String),
    #[error("Resource parse error at '{snippet}': {error:?}")]
    ParseResource {
        #[source]
        error: ParserError,
        snippet: String,
    },
    #[error("No embedded interface strings for '{0}'")]
    LocalesNotFound(String),
}

impl UError for LocalizationError {
    fn code(&self) -> i32 {
        1
    }
}

pub const DEFAULT_LOCALE: &str = "en-US";

include!(concat!(env!("OUT_DIR"), "/embedded_locales.rs"));

struct Localizer {
    bundle: FluentBundle<&'static FluentResource>,
}

impl Localizer {
    fn format(
        &self,
        id: &str,
        args: Option<&FluentArgs>,
    ) -> String {
        if let Some(message) = self
            .bundle
            .get_message(id)
            .and_then(|m| m.value())
        {
            let mut errs = Vec::new();
            return self
                .bundle
                .format_pattern(message, args, &mut errs)
                .to_string();
        }

        if let Some(message) = errors_message(id, args) {
            return message;
        }

        id.to_string()
    }
}

fn errors_message(
    id: &str,
    args: Option<&FluentArgs>,
) -> Option<String> {
    ERRORS_BUNDLE.with(|cell| {
        let bundle = cell
            .get_or_init(build_errors_bundle)
            .as_ref()?;
        let message = bundle.get_message(id)?.value()?;
        let mut errs = Vec::new();
        Some(
            bundle
                .format_pattern(message, args, &mut errs)
                .to_string(),
        )
    })
}

fn build_errors_bundle() -> Option<FluentBundle<FluentResource>> {
    let content = get_embedded_locale("uucore-errors/en-US.ftl")?;
    let resource = parse_fluent_resource_owned(content).ok()?;
    let locale = DEFAULT_LOCALE.parse().ok()?;
    let mut bundle = FluentBundle::new(vec![locale]);
    bundle.set_use_isolating(false);
    bundle.add_resource_overriding(resource);
    Some(bundle)
}

thread_local! {
    static LOCALIZER: RefCell<Option<Localizer>> = const { RefCell::new(None) };
    static LOCALIZED_UTIL: RefCell<Option<String>> = const { RefCell::new(None) };
    static ERRORS_BUNDLE: OnceLock<Option<FluentBundle<FluentResource>>> =
        const { OnceLock::new() };
}

fn parse_fluent_resource_owned(
    content: &str
) -> Result<FluentResource, LocalizationError> {
    FluentResource::try_new(content.to_string()).map_err(
        |(_partial, errs): (FluentResource, Vec<ParserError>)| {
            if let Some(first_err) = errs.into_iter().next() {
                let snippet = first_err
                    .slice
                    .clone()
                    .and_then(|range| content.get(range))
                    .unwrap_or("")
                    .to_string();
                LocalizationError::ParseResource {
                    error: first_err,
                    snippet,
                }
            } else {
                LocalizationError::LocalesNotFound(
                    "parse error without details".to_string(),
                )
            }
        },
    )
}

fn parse_cached(
    content: &'static str,
    cache: &'static OnceLock<FluentResource>,
) -> Result<&'static FluentResource, LocalizationError> {
    if let Some(resource) = cache.get() {
        return Ok(resource);
    }
    let resource = parse_fluent_resource_owned(content)?;
    Ok(cache.get_or_init(|| resource))
}

static UUCORE_FLUENT: OnceLock<FluentResource> = OnceLock::new();
static CHECKSUM_FLUENT: OnceLock<FluentResource> = OnceLock::new();

fn create_english_bundle(
    util_name: &str
) -> Result<FluentBundle<&'static FluentResource>, LocalizationError>
{
    let locale = DEFAULT_LOCALE
        .parse()
        .expect("Default locale should always be valid");
    let mut bundle: FluentBundle<&'static FluentResource> =
        FluentBundle::new(vec![locale]);
    bundle.set_use_isolating(false);

    if let Some(content) = get_embedded_locale("uucore/en-US.ftl") {
        bundle.add_resource_overriding(parse_cached(
            content,
            &UUCORE_FLUENT,
        )?);
    }

    if util_name.ends_with("sum")
        && let Some(content) =
        get_embedded_locale("checksum_common/en-US.ftl")
    {
        bundle.add_resource_overriding(parse_cached(
            content,
            &CHECKSUM_FLUENT,
        )?);
    }

    let key = format!("{util_name}/en-US.ftl");
    if let Some(content) = get_embedded_locale(&key) {
        let resource = parse_fluent_resource_owned(content)?;
        bundle
            .add_resource_overriding(Box::leak(Box::new(resource)));
    }

    if bundle.has_message("common-error")
        || bundle.has_message(&format!("{util_name}-about"))
    {
        Ok(bundle)
    } else {
        Err(LocalizationError::LocalesNotFound(
            util_name.to_string(),
        ))
    }
}

fn get_message_internal(
    id: &str,
    args: Option<FluentArgs>,
) -> String {
    LOCALIZER.with_borrow(|slot| {
        slot.as_ref().map_or_else(
            || id.to_string(),
            |loc| loc.format(id, args.as_ref()),
        )
    })
}

/// Retrieves an embedded US-English message by its identifier.
pub fn get_message(id: &str) -> String {
    get_message_internal(id, None)
}

/// Retrieves an embedded US-English message with variable substitution.
pub fn get_message_with_args(
    id: &str,
    ftl_args: FluentArgs,
) -> String {
    get_message_internal(id, Some(ftl_args))
}

/// The value as an `i64` when Fluent can represent it exactly, else `None`.
#[doc(hidden)]
pub fn exact_fluent_integer(s: &str) -> Option<i64> {
    const MAX_EXACT: i64 = 1 << 53;
    s.parse::<i64>()
     .ok()
     .filter(|n| n.abs() <= MAX_EXACT)
}

/// Whether `s` is a plain decimal integer literal, with an optional sign.
#[doc(hidden)]
pub fn is_integer_literal(s: &str) -> bool {
    let digits = s.strip_prefix(['-', '+']).unwrap_or(s);
    !digits.is_empty()
        && digits
        .bytes()
        .all(|b| b.is_ascii_digit())
}

/// Initializes the embedded US-English interface strings for a utility.
///
/// All strings live in the executable; no locale directory or environment
/// variable is consulted. Once a utility's messages are loaded, a later call
/// for a different name only replaces them when that name has its own embedded
/// resource. Clap sets the template up from the executable name, which need not
/// match the utility (a renamed binary, for example) and would otherwise leave
/// only the shared messages in place.
pub fn setup_localization(p: &str) -> Result<(), LocalizationError> {
    if LOCALIZED_UTIL.with_borrow(|util| util.as_deref() == Some(p))
    {
        return Ok(());
    }

    if LOCALIZER.with_borrow(Option::is_some)
        && get_embedded_locale(&format!("{p}/en-US.ftl")).is_none()
    {
        return Ok(());
    }

    let bundle = create_english_bundle(p)?;
    LOCALIZER
        .with_borrow_mut(|slot| *slot = Some(Localizer { bundle }));
    LOCALIZED_UTIL
        .with_borrow_mut(|util| *util = Some(p.to_string()));
    Ok(())
}

/// Macro for retrieving interface messages, substituting arguments as text.
#[macro_export]
macro_rules! translate_text {
    ($id:expr, $($key:expr => $value:expr),+ $(,)?) => {{
        let mut args = fluent::FluentArgs::new();
        $(
            args.set($key, $value.to_string());
        )+
        $crate::locale::get_message_with_args($id, args)
    }};
}

/// Macro for retrieving interface messages with optional arguments.
#[macro_export]
macro_rules! translate {
    ($id:expr) => {
        $crate::locale::get_message($id)
    };
    ($id:expr, $($key:expr => $value:expr),+ $(,)?) => {{
        let mut args = fluent::FluentArgs::new();
        $(
            let value_str = $value.to_string();
            if let Some(num_val) = $crate::locale::exact_fluent_integer(&value_str) {
                args.set($key, num_val);
            } else if $crate::locale::is_integer_literal(&value_str) {
                args.set($key, value_str);
            } else if let Ok(float_val) = value_str.parse::<f64>() {
                args.set($key, float_val);
            } else {
                args.set($key, value_str);
            }
        )+
        $crate::locale::get_message_with_args($id, args)
    }};
}

pub use translate;

pub use translate_text;
