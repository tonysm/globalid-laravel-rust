# Global IDs

A Global ID is an app-wide URI that identifies a model, such as `gid://my-app/post/1`. It's useful when one place has to
refer to models of different types: a polymorphic list of attachments, a job argument, or a `<select>` that mixes posts
and videos.

## Creating Global IDs

Every model gets `to_global_id()` from the `GlobalIdentification` trait, and `to_gid()` as a shorter alias:

```rust,no_run
# use laravel::model::model;
# #[model] pub struct Post { pub id: i64, pub title: String }
# fn example(post: Post) {
use globalid::GlobalIdentification;

let gid = post.to_global_id();

gid.to_string();     // "gid://my-app/post/1"
gid.app();           // "my-app"
gid.model_name();    // "post"
gid.model_id();      // "1"
# }
```

The model name is the model's morph name: its struct's name in snake case, or what `#[model(morph = "..")]` sets. It's
the same name the model's polymorphic relationships store.

A Global ID may carry params in its query string, and another app:

```rust,no_run
# use laravel::model::model;
# #[model] pub struct Post { pub id: i64, pub title: String }
# fn example(post: Post) -> Result<(), globalid::Error> {
# use globalid::GlobalIdentification;
let gid = post.to_global_id().with_param("tenant", "acme");

gid.to_string();         // "gid://my-app/post/1?tenant=acme"
gid.param("tenant");     // Some("acme")

let gid = post.to_global_id().with_app("blog")?;    // "gid://blog/post/1"
# Ok(()) }
```

## Parsing Global IDs

`GlobalId::parse` reads a Global ID back, from its URI or from the base64 form that `to_param()` writes, which fits in
places where a URI doesn't, such as a URL:

```rust
use globalid::GlobalId;

let gid = GlobalId::parse("gid://my-app/post/1")?;

assert_eq!(gid.to_param(), "Z2lkOi8vbXktYXBwL3Bvc3QvMQ");
assert_eq!(GlobalId::parse("Z2lkOi8vbXktYXBwL3Bvc3QvMQ")?, gid);
# Ok::<(), globalid::GidError>(())
```

To load the model a Global ID points to, see [Locating](locating.md).

## Global IDs of the PHP package

The URIs are the same as the ones [GlobalID for Laravel](https://github.com/tonysm/globalid-laravel) writes, except for
the model name: the PHP package writes the model's class, such as `App\Models\Post`, unless the PHP application has a
morph map. Global IDs of a PHP application only point to models in Rust when its morph map uses the same names as the
models' morph names.
