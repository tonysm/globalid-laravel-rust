//! # GlobalID for Laravel Rust
//!
//! App-wide URIs that identify a model, such as `gid://my-app/post/1`, and signed versions of
//! them that can't be tampered with. It's the Rust port of
//! [GlobalID for Laravel](https://github.com/tonysm/globalid-laravel), which was inspired by the
//! [GlobalID Rails gem](https://github.com/rails/globalid).
//!
//! See `SPEC.md` for the design. The features land one pull request at a time.

#![warn(missing_docs)]

mod error;
mod gid;

pub use crate::error::{Error, GidError};
pub use crate::gid::Gid;
