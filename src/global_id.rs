//! Global IDs and the extension trait that makes them from models.

use std::fmt;
use std::str::FromStr;

use base64::Engine;
use base64::alphabet::STANDARD;
use base64::engine::DecodePaddingMode;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, STANDARD_NO_PAD};
use laravel::model::Model;

use crate::error::{Error, GidError};
use crate::gid::Gid;
use crate::locate::Locate;
use crate::locator::Locators;
use crate::many::LocateMany;
use crate::signed::SignedGlobalId;

/// Decodes base64 with or without the trailing `=`.
pub(crate) const LENIENT: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// An app-wide URI that identifies a model, such as `gid://my-app/post/1`.
///
/// Make one from a model with [`GlobalIdentification`], or parse one back:
///
/// ```
/// use globalid::GlobalId;
///
/// let gid = GlobalId::parse("gid://my-app/post/1")?;
///
/// assert_eq!(gid.app(), "my-app");
/// assert_eq!(gid.model_name(), "post");
/// assert_eq!(gid.model_id(), "1");
/// assert_eq!(gid.to_param(), "Z2lkOi8vbXktYXBwL3Bvc3QvMQ");
///
/// assert_eq!(GlobalId::parse("Z2lkOi8vbXktYXBwL3Bvc3QvMQ")?, gid);
/// # Ok::<(), globalid::GidError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GlobalId {
    gid: Gid,
}

impl GlobalId {
    /// Parses a Global ID from its URI, or from the base64 form that
    /// [`to_param`](Self::to_param) writes.
    ///
    /// # Errors
    ///
    /// Returns why the string isn't a `gid://` URI when it's neither form.
    pub fn parse(gid: &str) -> Result<Self, GidError> {
        Gid::parse(gid).map(Self::from).or_else(|error| {
            LENIENT
                .decode(gid)
                .ok()
                .and_then(|decoded| String::from_utf8(decoded).ok())
                .and_then(|decoded| Gid::parse(&decoded).ok())
                .map(Self::from)
                .ok_or(error)
        })
    }

    /// Parses a Global ID and loads what it points to.
    ///
    /// ```no_run
    /// # use laravel::model::model;
    /// # #[model] pub struct Post { pub id: i64 }
    /// # async fn example(raw: &str) -> laravel::Result<()> {
    /// use globalid::GlobalId;
    ///
    /// let post: Option<Post> = GlobalId::find::<Post>(raw).await?;
    /// # Ok(()) }
    /// ```
    ///
    /// A string that isn't a Global ID gives `Ok(None)`, like a Global ID that points to nothing,
    /// so input from users never turns into an error.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`locate`](Self::locate).
    pub async fn find<T: Locate>(gid: &str) -> laravel::Result<Option<T>> {
        match Self::parse(gid) {
            Ok(gid) => gid.locate().await,
            Err(_) => Ok(None),
        }
    }

    /// Loads what the Global ID points to.
    ///
    /// ```no_run
    /// # use laravel::model::model;
    /// # #[model] pub struct Post { pub id: i64 }
    /// # async fn example(gid: globalid::GlobalId) -> laravel::Result<()> {
    /// let post: Option<Post> = gid.locate::<Post>().await?;
    /// # Ok(()) }
    /// ```
    ///
    /// Returns `Ok(None)` when nothing has the model ID, and when the model name isn't one `T`
    /// [accepts](Locate::accepts).
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownApp`] when the Global ID belongs to another app that has no
    /// [locator](crate::Locators) for `T`, and an error when the database query fails.
    pub async fn locate<T: Locate>(&self) -> laravel::Result<Option<T>> {
        if !T::accepts(self.model_name()) {
            return Ok(None);
        }

        if let Some(locator) = laravel::resolve::<Locators>().await?.get::<T>(self.app()) {
            return locator.locate(self).await;
        }

        self.ensure_local()?;

        T::locate(self).await
    }

    /// Loads what each Global ID points to, in the order given.
    ///
    /// ```no_run
    /// # use laravel::model::model;
    /// # #[model] pub struct Post { pub id: i64 }
    /// # async fn example(gids: Vec<String>) -> laravel::Result<()> {
    /// use globalid::GlobalId;
    ///
    /// let posts: Vec<Post> = GlobalId::locate_many::<Post>(&gids).await?;
    /// let posts: Vec<Post> = GlobalId::locate_many::<Post>(&gids).ignore_missing().await?;
    /// # Ok(()) }
    /// ```
    ///
    /// It takes Global IDs, or strings in either of the forms [`parse`](Self::parse) reads. Strings
    /// that aren't Global IDs, and Global IDs whose model name `T` doesn't
    /// [accept](Locate::accepts), are skipped. Models load with one query per
    /// model.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ModelNotFound`] when a Global ID points to nothing, unless
    /// [`ignore_missing`](LocateMany::ignore_missing) leaves those out, and the errors of
    /// [`locate`](Self::locate).
    pub fn locate_many<T: Locate>(gids: impl IntoIterator<Item: ToString>) -> LocateMany<T> {
        LocateMany::new(gids)
    }

    /// Fails unless the Global ID belongs to this app. Other apps need a [`Locator`](crate::Locator).
    pub(crate) fn ensure_local(&self) -> Result<(), Error> {
        if self.app().eq_ignore_ascii_case(&Self::app_name()) {
            Ok(())
        } else {
            Err(Error::UnknownApp(self.app().to_owned()))
        }
    }

    /// The app name new Global IDs get: `GLOBALID_APP_NAME`, or else `APP_NAME`, as a slug.
    ///
    /// # Panics
    ///
    /// Panics when it's called outside the application, and when the name isn't valid, which the
    /// [`GlobalIdServiceProvider`](crate::GlobalIdServiceProvider) checks when the application
    /// boots.
    #[must_use]
    pub fn app_name() -> String {
        match crate::config::app_name(&laravel::config()) {
            Ok(name) => name,
            Err(error) => panic!("{error}"),
        }
    }

    /// Replaces the app.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidApp`] when the app isn't a valid host.
    pub fn with_app(self, app: impl Into<String>) -> Result<Self, Error> {
        Ok(Self {
            gid: self.gid.with_app(app)?,
        })
    }

    /// Sets a param, which the URI keeps in its query string.
    #[must_use]
    pub fn with_param(self, key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            gid: self.gid.with_param(key, value),
        }
    }

    /// The app, the URI's host.
    pub fn app(&self) -> &str {
        self.gid.app()
    }

    /// The model name, such as `post`.
    pub fn model_name(&self) -> &str {
        self.gid.model_name()
    }

    /// The model ID.
    pub fn model_id(&self) -> &str {
        self.gid.model_id()
    }

    /// The value of a param.
    pub fn param(&self, key: &str) -> Option<&str> {
        self.gid.param(key)
    }

    /// The URI.
    pub fn gid(&self) -> &Gid {
        &self.gid
    }

    /// The URI in base64, without the trailing `=`, for places where a URI doesn't fit, such as
    /// a form field or a URL. [`parse`](Self::parse) reads it back.
    #[must_use]
    pub fn to_param(&self) -> String {
        STANDARD_NO_PAD.encode(self.to_string())
    }
}

impl From<Gid> for GlobalId {
    fn from(gid: Gid) -> Self {
        Self { gid }
    }
}

impl fmt::Display for GlobalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.gid.fmt(f)
    }
}

impl FromStr for GlobalId {
    type Err = GidError;

    fn from_str(gid: &str) -> Result<Self, Self::Err> {
        Self::parse(gid)
    }
}

/// Makes Global IDs from a model.
///
/// Every [`#[model]`](laravel::model::model) implements it. The model name in the URI is the
/// model's morph name, such as `post` for `Post`, which `#[model(morph = "..")]` changes.
///
/// ```no_run
/// # use laravel::model::model;
/// # #[model] pub struct Post { pub id: i64 }
/// # fn example(post: Post) {
/// use globalid::GlobalIdentification;
///
/// post.to_global_id();                                  // gid://my-app/post/1
/// post.to_global_id().with_param("tenant", "acme");     // gid://my-app/post/1?tenant=acme
/// post.to_signed_global_id().for_purpose("sharing");    // eyJzZ2lkIjoi…--3f2a…
/// # }
/// ```
pub trait GlobalIdentification {
    /// The model's Global ID, with the [app name](GlobalId::app_name) from the configuration.
    ///
    /// # Panics
    ///
    /// Panics when it's called outside the application, and when the model's key is empty.
    fn to_global_id(&self) -> GlobalId;

    /// An alias of [`to_global_id`](Self::to_global_id).
    fn to_gid(&self) -> GlobalId {
        self.to_global_id()
    }

    /// The model's Global ID, signed for the default purpose and expiring after the configured
    /// [`expires_in`](crate::GlobalIdConfig::expires_in). See [`SignedGlobalId`].
    ///
    /// # Panics
    ///
    /// Panics when it's called outside the application, and when the model's key is empty.
    fn to_signed_global_id(&self) -> SignedGlobalId {
        SignedGlobalId::new(self.to_global_id())
    }

    /// An alias of [`to_signed_global_id`](Self::to_signed_global_id).
    fn to_sgid(&self) -> SignedGlobalId {
        self.to_signed_global_id()
    }
}

impl<M: Model> GlobalIdentification for M {
    fn to_global_id(&self) -> GlobalId {
        let key = M::META.key.get(self).to_string();

        match Gid::new(GlobalId::app_name(), M::META.morph, key) {
            Ok(gid) => GlobalId::from(gid),
            Err(error) => panic!("Can't make a Global ID for a `{}`: {error}", M::META.name),
        }
    }
}
