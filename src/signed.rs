//! Signed Global IDs.

use std::fmt;
use std::future::{Future, IntoFuture};
use std::marker::PhantomData;
use std::pin::Pin;

use laravel::time::{Dates, Span, Timestamp};

use crate::config::GlobalIdConfig;
use crate::error::Error;
use crate::global_id::GlobalId;
use crate::locate::Locate;
use crate::many::LocateManySigned;
use crate::verifier::Verifier;

/// A Global ID signed with the application's key, so it can't be tampered with, for a purpose
/// and until an expiration.
///
/// Make one from a model with
/// [`to_signed_global_id`](crate::GlobalIdentification::to_signed_global_id), and parse it back
/// with the same purpose:
///
/// ```no_run
/// # use laravel::model::model;
/// # #[model] pub struct Post { pub id: i64 }
/// # async fn example(post: Post) -> laravel::Result<()> {
/// use globalid::{GlobalIdentification, SignedGlobalId};
/// use laravel::time::ToSpan;
///
/// let sgid = post.to_signed_global_id().for_purpose("sharing").expires_in(7.days());
/// let token = sgid.to_string();                              // "eyJzZ2lkIjoi…--3f2a…"
///
/// let post: Option<Post> = SignedGlobalId::find::<Post>(&token).for_purpose("sharing").await?;
/// # Ok(()) }
/// ```
///
/// A token signed with a key in `APP_PREVIOUS_KEYS` still verifies, so rotating `APP_KEY` doesn't
/// invalidate the tokens out there. The tokens are the same as the PHP package's, so a PHP app with
/// the same `APP_KEY` reads them too.
#[derive(Debug, Clone)]
pub struct SignedGlobalId {
    global_id: GlobalId,
    purpose: String,
    expiration: Option<Timestamp>,
}

impl SignedGlobalId {
    /// The purpose of Signed Global IDs that don't set one.
    pub const DEFAULT_PURPOSE: &str = "default";

    /// Signs a Global ID, for the default purpose, expiring after the configured
    /// [`expires_in`](GlobalIdConfig::expires_in).
    ///
    /// # Panics
    ///
    /// Panics when it's called outside the application.
    #[must_use]
    pub fn new(global_id: GlobalId) -> Self {
        let expiration = laravel::config()
            .section::<GlobalIdConfig>()
            .expires_in
            .map(expires_after);

        Self {
            global_id,
            purpose: Self::DEFAULT_PURPOSE.to_owned(),
            expiration,
        }
    }

    /// Verifies a token signed for the default purpose.
    ///
    /// # Errors
    ///
    /// See [`parse_for`](Self::parse_for).
    pub fn parse(sgid: &str) -> Result<Self, Error> {
        Self::parse_for(sgid, Self::DEFAULT_PURPOSE)
    }

    /// Verifies a token signed for `purpose`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidSignature`] when the token isn't signed by one of the application's
    /// keys, [`Error::Expired`] when its expiration has passed, [`Error::WrongPurpose`] when it's
    /// for another purpose, and [`Error::Gid`] when what it signs isn't a Global ID.
    ///
    /// # Panics
    ///
    /// Panics when it's called outside the application.
    pub fn parse_for(sgid: &str, purpose: &str) -> Result<Self, Error> {
        let payload = Verifier::new(&laravel::config()).verify(sgid)?;

        let expiration = match payload.expires_at {
            Some(expires_at) => Some(expires_at.parse::<Timestamp>().map_err(|_| Error::InvalidSignature)?),
            None => None,
        };

        if expiration.is_some_and(|expiration| expiration < laravel::now().timestamp()) {
            return Err(Error::Expired);
        }

        if payload.purpose != purpose {
            return Err(Error::WrongPurpose);
        }

        Ok(Self {
            global_id: GlobalId::parse(&payload.sgid)?,
            purpose: payload.purpose,
            expiration,
        })
    }

    /// Verifies a token and loads what it points to.
    ///
    /// ```no_run
    /// # use laravel::model::model;
    /// # #[model] pub struct Post { pub id: i64 }
    /// # async fn example(token: &str) -> laravel::Result<()> {
    /// use globalid::SignedGlobalId;
    ///
    /// let post: Option<Post> = SignedGlobalId::find::<Post>(token).await?;
    /// let post: Option<Post> = SignedGlobalId::find::<Post>(token).for_purpose("sharing").await?;
    /// # Ok(()) }
    /// ```
    ///
    /// A token that doesn't verify, has expired or is for another purpose gives `Ok(None)`, like a
    /// Global ID that points to nothing. Errors are those of [`GlobalId::locate`].
    pub fn find<T: Locate>(sgid: impl Into<String>) -> Find<T> {
        Find {
            sgid: sgid.into(),
            purpose: Self::DEFAULT_PURPOSE.to_owned(),
            target: PhantomData,
        }
    }

    /// Verifies many tokens and loads what each one points to, in the order given.
    ///
    /// ```no_run
    /// # use laravel::model::model;
    /// # #[model] pub struct Post { pub id: i64 }
    /// # async fn example(tokens: Vec<String>) -> laravel::Result<()> {
    /// use globalid::SignedGlobalId;
    ///
    /// let posts: Vec<Post> = SignedGlobalId::locate_many::<Post>(&tokens).for_purpose("sharing").await?;
    /// # Ok(()) }
    /// ```
    ///
    /// It takes Signed Global IDs or tokens, and verifies each one for the purpose, as the PHP
    /// package does. Those that don't verify are skipped, like the Global IDs that
    /// [`GlobalId::locate_many`] skips.
    ///
    /// # Errors
    ///
    /// See [`GlobalId::locate_many`].
    pub fn locate_many<T: Locate>(sgids: impl IntoIterator<Item: ToString>) -> LocateManySigned<T> {
        LocateManySigned::new(sgids)
    }

    /// Sets the purpose, which parsing the token must name.
    #[must_use]
    pub fn for_purpose(mut self, purpose: impl Into<String>) -> Self {
        self.purpose = purpose.into();
        self
    }

    /// Expires the token after `span`, from now.
    #[must_use]
    pub fn expires_in(mut self, span: Span) -> Self {
        self.expiration = Some(expires_after(span));
        self
    }

    /// Expires the token at `expiration`.
    #[must_use]
    pub fn expires_at(mut self, expiration: impl Into<Timestamp>) -> Self {
        self.expiration = Some(expiration.into());
        self
    }

    /// Makes the token valid forever.
    #[must_use]
    pub fn never_expires(mut self) -> Self {
        self.expiration = None;
        self
    }

    /// Replaces the app of the Global ID.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidApp`] when the app isn't a valid host.
    pub fn with_app(mut self, app: impl Into<String>) -> Result<Self, Error> {
        self.global_id = self.global_id.with_app(app)?;
        Ok(self)
    }

    /// Sets a param of the Global ID.
    #[must_use]
    pub fn with_param(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.global_id = self.global_id.with_param(key, value);
        self
    }

    /// Loads what the Global ID points to. The token was verified when it was parsed.
    ///
    /// # Errors
    ///
    /// See [`GlobalId::locate`].
    pub async fn locate<T: Locate>(&self) -> laravel::Result<Option<T>> {
        self.global_id.locate().await
    }

    /// The signed Global ID.
    pub fn global_id(&self) -> &GlobalId {
        &self.global_id
    }

    /// The purpose.
    pub fn purpose(&self) -> &str {
        &self.purpose
    }

    /// When the token expires, or `None` when it never does.
    pub fn expiration(&self) -> Option<Timestamp> {
        self.expiration
    }

    /// The signed token, the same as [`to_string`](ToString::to_string).
    #[must_use]
    pub fn to_param(&self) -> String {
        self.to_string()
    }
}

/// Writes the signed token.
///
/// # Panics
///
/// Panics when it's called outside the application, and when `APP_KEY` isn't set.
impl fmt::Display for SignedGlobalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let expires_at = self
            .expiration
            .map(|expiration| expiration.strftime("%Y-%m-%dT%H:%M:%SZ").to_string());

        let token = Verifier::new(&laravel::config()).generate(
            &self.global_id.to_string(),
            &self.purpose,
            expires_at.as_deref(),
        );

        f.write_str(&token)
    }
}

/// Two Signed Global IDs are equal when they sign the same Global ID for the same purpose.
impl PartialEq for SignedGlobalId {
    fn eq(&self, other: &Self) -> bool {
        self.global_id == other.global_id && self.purpose == other.purpose
    }
}

impl Eq for SignedGlobalId {}

/// Verifies a token and loads what it points to, once awaited. [`SignedGlobalId::find`] makes
/// one.
#[must_use = "a `Find` does nothing until it's awaited"]
pub struct Find<T> {
    sgid: String,
    purpose: String,
    target: PhantomData<fn() -> T>,
}

impl<T> Find<T> {
    /// Sets the purpose the token must be signed for.
    pub fn for_purpose(mut self, purpose: impl Into<String>) -> Self {
        self.purpose = purpose.into();
        self
    }
}

impl<T: Locate> IntoFuture for Find<T> {
    type Output = laravel::Result<Option<T>>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            match SignedGlobalId::parse_for(&self.sgid, &self.purpose) {
                Ok(sgid) => sgid.locate().await,
                Err(_) => Ok(None),
            }
        })
    }
}

fn expires_after(span: Span) -> Timestamp {
    laravel::now().plus(span).timestamp()
}
