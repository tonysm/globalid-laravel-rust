//! The errors this crate returns.

use laravel::errors::Status;

/// An error from creating, parsing or locating a Global ID.
///
/// It converts into `laravel::Error` with `?`. [`ModelNotFound`](Self::ModelNotFound) responds
/// with a `404`, like `find_or_fail`. Every other variant responds with a `500`: it means a bug or
/// a misconfiguration, not bad input.
#[derive(Debug, thiserror::Error, Status)]
#[non_exhaustive]
pub enum Error {
    /// The string isn't a valid `gid://` URI.
    #[error("Invalid GlobalID: {0}")]
    Gid(#[from] GidError),

    /// The app name isn't valid as the host of a `gid://` URI.
    #[error("Invalid app name \"{0}\". Must be alphanumeric and not contain underscores.")]
    InvalidApp(String),

    /// The Signed Global ID isn't signed by one of the application's keys, or isn't a Signed
    /// Global ID at all.
    #[error("The Signed Global ID's signature is invalid.")]
    InvalidSignature,

    /// The Signed Global ID's expiration has passed.
    #[error("The Signed Global ID has expired.")]
    Expired,

    /// The Signed Global ID was signed for another purpose.
    #[error("The Signed Global ID is for another purpose.")]
    WrongPurpose,

    /// The Global ID belongs to another app, and no locator is registered for it.
    #[error("No locator is registered for the app \"{0}\".")]
    UnknownApp(String),

    /// A Global ID passed to `locate_many` points to nothing.
    #[error("One or many of the models passed to locate_many couldn't be found.")]
    #[status(404)]
    ModelNotFound,
}

/// Why a string isn't a valid `gid://` URI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GidError {
    /// The URI's scheme isn't `gid`.
    #[error("the URI's scheme isn't `gid://`")]
    BadUri,

    /// The app, the URI's host, is missing or has characters other than letters, digits and `-`.
    #[error("the app is missing or isn't alphanumeric")]
    InvalidHost,

    /// The model name, the first segment of the path, is missing.
    #[error("the model name is missing")]
    MissingPath,

    /// The model ID, the second and last segment of the path, is missing, or there are more
    /// segments after it.
    #[error("the model ID is missing")]
    MissingModelId,
}
