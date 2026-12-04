//! The `gid://` URI.

use std::fmt;
use std::str::FromStr;

use crate::error::{Error, GidError};

/// A parsed `gid://{app}/{model_name}/{model_id}?{params}` URI.
///
/// A `Gid` is only the URI: it knows nothing about models, configuration or signing. Most code
/// uses [`GlobalId`](crate::GlobalId), which wraps one.
///
/// ```
/// use globalid::Gid;
///
/// let gid = Gid::parse("gid://my-app/post/1?tenant=acme")?;
///
/// assert_eq!(gid.app(), "my-app");
/// assert_eq!(gid.model_name(), "post");
/// assert_eq!(gid.model_id(), "1");
/// assert_eq!(gid.param("tenant"), Some("acme"));
/// assert_eq!(gid.to_string(), "gid://my-app/post/1?tenant=acme");
///
/// let built = Gid::new("my-app", "post", "1")?.with_param("tenant", "acme");
///
/// assert_eq!(built, gid);
/// # Ok::<(), globalid::Error>(())
/// ```
///
/// The model name and ID are written with PHP's `urlencode`, and the params with PHP's
/// `http_build_query`, so the URIs are the same as the ones the PHP package writes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Gid {
    app: String,
    model_name: String,
    model_id: String,
    params: Vec<(String, String)>,
}

impl Gid {
    /// The URI scheme.
    pub const SCHEME: &str = "gid";

    /// Creates a `Gid` from its parts.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidApp`] when the app isn't a valid host, and [`Error::Gid`] when the
    /// model name or ID is empty, since the URI couldn't be parsed back.
    pub fn new(
        app: impl Into<String>,
        model_name: impl Into<String>,
        model_id: impl Into<String>,
    ) -> Result<Self, Error> {
        let app = app.into();
        Self::validate_app(&app)?;

        let model_name = model_name.into();
        if model_name.is_empty() {
            return Err(GidError::MissingPath.into());
        }

        let model_id = model_id.into();
        if model_id.is_empty() {
            return Err(GidError::MissingModelId.into());
        }

        Ok(Self {
            app,
            model_name,
            model_id,
            params: Vec::new(),
        })
    }

    /// Parses a `gid://` URI.
    ///
    /// The model name and ID are url-decoded. A param given several times, as in
    /// `multi[]=one&multi[]=two`, keeps its last value.
    ///
    /// # Errors
    ///
    /// Returns the [`GidError`] that says why the string isn't a valid `gid://` URI.
    pub fn parse(gid: &str) -> Result<Self, GidError> {
        let rest = gid
            .strip_prefix(Self::SCHEME)
            .and_then(|rest| rest.strip_prefix("://"))
            .ok_or(GidError::BadUri)?;

        let rest = rest.split_once('#').map_or(rest, |(before, _)| before);
        let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));

        if !is_valid_app(host) {
            return Err(GidError::InvalidHost);
        }

        let mut segments = path.trim_matches('/').split('/');

        let model_name = segments
            .next()
            .filter(|name| !name.is_empty())
            .ok_or(GidError::MissingPath)?;

        let (Some(model_id), None) = (segments.next(), segments.next()) else {
            return Err(GidError::MissingModelId);
        };

        Ok(Self {
            app: host.to_owned(),
            model_name: urldecode(model_name),
            model_id: urldecode(model_id),
            params: parse_query(query),
        })
    }

    /// Checks that `app` can be the host of a `gid://` URI: letters, digits and `-`, with no
    /// underscores.
    ///
    /// ```
    /// use globalid::Gid;
    ///
    /// assert!(Gid::validate_app("rich-text-laravel").is_ok());
    /// assert!(Gid::validate_app("rich_text").is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidApp`] when it can't.
    pub fn validate_app(app: &str) -> Result<&str, Error> {
        if is_valid_app(app) {
            Ok(app)
        } else {
            Err(Error::InvalidApp(app.to_owned()))
        }
    }

    /// Replaces the app.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidApp`] when the app isn't a valid host.
    pub fn with_app(mut self, app: impl Into<String>) -> Result<Self, Error> {
        let app = app.into();
        Self::validate_app(&app)?;
        self.app = app;

        Ok(self)
    }

    /// Sets a param. Setting a param that's already there replaces its value and keeps its place.
    #[must_use]
    pub fn with_param(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        insert(&mut self.params, key.into(), value.into());
        self
    }

    /// The app, the URI's host.
    pub fn app(&self) -> &str {
        &self.app
    }

    /// The model name, such as `post`.
    pub fn model_name(&self) -> &str {
        &self.model_name
    }

    /// The model ID.
    pub fn model_id(&self) -> &str {
        &self.model_id
    }

    /// The value of a param, from the URI's query string.
    pub fn param(&self, key: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    /// Every param, in order.
    pub fn params(&self) -> impl Iterator<Item = (&str, &str)> {
        self.params.iter().map(|(key, value)| (key.as_str(), value.as_str()))
    }
}

impl fmt::Display for Gid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}://{}/{}/{}",
            Self::SCHEME,
            self.app,
            urlencode(&self.model_name),
            urlencode(&self.model_id),
        )?;

        for (index, (key, value)) in self.params.iter().enumerate() {
            let separator = if index == 0 { '?' } else { '&' };
            write!(f, "{separator}{}={}", urlencode(key), urlencode(value))?;
        }

        Ok(())
    }
}

impl FromStr for Gid {
    type Err = GidError;

    fn from_str(gid: &str) -> Result<Self, Self::Err> {
        Self::parse(gid)
    }
}

fn is_valid_app(app: &str) -> bool {
    !app.is_empty() && app.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Parses a query string like PHP's `parse_str`, keeping one value per name: a name given more
/// than once, or with brackets (`multi[]`), keeps its last value.
fn parse_query(query: &str) -> Vec<(String, String)> {
    let mut params = Vec::new();

    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = urldecode(key);

        // PHP turns `name[]` and `name[key]` into arrays. Like the Rails gem, a Global ID's params
        // hold one value each, so only the name before the brackets counts...
        let name = key.split_once('[').map_or(key.as_str(), |(name, _)| name);

        if name.is_empty() {
            continue;
        }

        insert(&mut params, name.to_owned(), urldecode(value));
    }

    params
}

fn insert(params: &mut Vec<(String, String)>, key: String, value: String) {
    match params.iter_mut().find(|(name, _)| *name == key) {
        Some((_, existing)) => *existing = value,
        None => params.push((key, value)),
    }
}

/// Encodes like PHP's `urlencode`: letters, digits, `-`, `_` and `.` stay, a space becomes `+`,
/// and every other byte becomes `%XX`.
fn urlencode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());

    for byte in value.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => encoded.push(byte as char),
            b' ' => encoded.push('+'),
            _ => {
                use fmt::Write;
                let _ = write!(encoded, "%{byte:02X}");
            }
        }
    }

    encoded
}

/// Decodes like PHP's `urldecode`: `+` becomes a space and `%XX` becomes its byte. A `%` that
/// isn't followed by two hex digits stays as it is.
fn urldecode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'+' => decoded.push(b' '),
            b'%' => match (hex(bytes.get(index + 1)), hex(bytes.get(index + 2))) {
                (Some(high), Some(low)) => {
                    decoded.push(high << 4 | low);
                    index += 2;
                }
                _ => decoded.push(b'%'),
            },
            byte => decoded.push(byte),
        }

        index += 1;
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

fn hex(byte: Option<&u8>) -> Option<u8> {
    (*byte? as char).to_digit(16).map(|digit| digit as u8)
}
