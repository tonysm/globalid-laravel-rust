# Signed Global IDs

A Signed Global ID is a Global ID signed with your application's `APP_KEY`, so it can't be tampered with. It's for
places where users can see the ID and send it back, such as an attachment in rich text, or an invitation link:

```rust,no_run
# use laravel::model::model;
# #[model] pub struct Post { pub id: i64, pub title: String }
# fn example(post: Post) {
use globalid::GlobalIdentification;

let sgid = post.to_signed_global_id();    // or `post.to_sgid()`
let token = sgid.to_string();             // "eyJzZ2lkIjoi…--3f2a…"
# }
```

`SignedGlobalId::find` verifies a token and loads the model it points to. A token that was tampered with, has expired or
is for another purpose gives `None`, like a token of a model that's gone:

```rust,no_run
# use laravel::model::model;
# #[model] pub struct Post { pub id: i64, pub title: String }
# async fn example(token: &str) -> laravel::Result<()> {
use globalid::SignedGlobalId;

let post: Option<Post> = SignedGlobalId::find::<Post>(token).await?;
# Ok(()) }
```

When you need to know why a token doesn't verify, `SignedGlobalId::parse` returns the reason:
`Error::InvalidSignature`, `Error::Expired` or `Error::WrongPurpose`.

## Purposes

A token is signed for a purpose, `default` unless you set one, and only verifies for that purpose. That keeps a token
made for one feature from being used in another:

```rust,no_run
# use laravel::model::model;
# #[model] pub struct User { pub id: i64 }
# async fn example(user: User) -> laravel::Result<()> {
use globalid::{GlobalIdentification, SignedGlobalId};

let token = user.to_signed_global_id().for_purpose("login").to_string();

SignedGlobalId::find::<User>(&token).for_purpose("login").await?;    // Some(user)
SignedGlobalId::find::<User>(&token).await?;                         // None
# Ok(()) }
```

## Expiration

Tokens expire after the configured [`expires_in`](installation.md#configuration), a month by default. Each token may
set its own:

```rust,no_run
# use laravel::model::model;
# #[model] pub struct Document { pub id: i64 }
# fn example(document: Document) -> laravel::Result<()> {
use globalid::GlobalIdentification;
use laravel::time::ToSpan;

document.to_signed_global_id().expires_in(2.hours());
document.to_signed_global_id().expires_at(laravel::now().end_of_day()?.timestamp());
document.to_signed_global_id().never_expires();
# Ok(()) }
```

Expiration uses the application's clock, so tests can travel in time with `app.travel(..)` instead of waiting.

## Rotating keys

Tokens signed with a key listed in `APP_PREVIOUS_KEYS` still verify after you rotate `APP_KEY`, and new tokens are
signed with the current key, the same way Laravel's encryption handles rotation.

## Tokens of the PHP package

The tokens are byte for byte the same as the ones [GlobalID for Laravel](https://github.com/tonysm/globalid-laravel)
signs, so a Rust application and a PHP application that share an `APP_KEY` verify each other's tokens, such as the
attachments stored in rich text content.
