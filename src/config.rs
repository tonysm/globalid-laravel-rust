//! The `globalid` configuration section.

use laravel::config::{Config, Section};
use laravel::str::Str;
use laravel::time::Span;

use crate::error::Error;
use crate::gid::Gid;

/// The `globalid` configuration section.
///
/// Every field can be set through its environment variable, or changed in an application's
/// `with_config` callback with `config.section_mut::<GlobalIdConfig>()`.
#[derive(Debug, Clone, Section)]
pub struct GlobalIdConfig {
    /// The app name in new Global IDs, the host of their URI. Without it, new Global IDs use
    /// `APP_NAME`. Either way, the name is turned into a slug, so `Rich Text Laravel` becomes
    /// `rich-text-laravel`.
    #[env("GLOBALID_APP_NAME")]
    pub app_name: Option<String>,

    /// How long new Signed Global IDs last, a month unless it's changed. `None` makes them last
    /// forever.
    ///
    /// It's a calendar span, so a month after January 31 is the end of February. Set it in
    /// `with_config`, as in `config.section_mut::<GlobalIdConfig>().expires_in = Some(7.days())`.
    #[section(default = Span::new().months(1))]
    pub expires_in: Option<Span>,
}

/// The app name for new Global IDs: `GLOBALID_APP_NAME`, or else `APP_NAME`, as an ASCII slug.
pub(crate) fn app_name(config: &Config) -> Result<String, Error> {
    let name = config
        .section::<GlobalIdConfig>()
        .app_name
        .as_deref()
        .unwrap_or(&config.app.name)
        .ascii()
        .slug();

    Gid::validate_app(&name)?;

    Ok(name)
}
