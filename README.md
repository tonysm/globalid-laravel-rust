# GlobalID for Laravel Rust

## Introduction

App-wide URIs that identify a model, such as `gid://my-app/post/1`, and signed versions of them that can't be tampered
with, for [Laravel Rust](https://laravel.com/rust). They let one place refer to models of different types, such as the
attachments of rich text, with an API that reads like the rest of your Rust code.

```rust,no_run
# use laravel::model::{model, morph};
# #[model] pub struct Post { pub id: i64, pub title: String }
# #[model] pub struct Image { pub id: i64, pub path: String }
# async fn example(post: Post) -> laravel::Result<()> {
use globalid::{GlobalId, GlobalIdentification, SignedGlobalId};

#[morph]
#[globalid::locatable]
pub enum Attachable {
    Post(Post),
    Image(Image),
}

let gid = post.to_global_id();                                         // gid://my-app/post/1
let post: Option<Post> = GlobalId::find::<Post>(&gid.to_string()).await?;

let token = Image::find(1).await?.unwrap().to_sgid().for_purpose("attachable").to_string();
let attachable = SignedGlobalId::find::<Attachable>(&token).for_purpose("attachable").await?;
# Ok(()) }
```

#### Inspiration

This package is the Rust port of [GlobalID for Laravel](https://github.com/tonysm/globalid-laravel), which was inspired
by the [GlobalID Rails gem](https://github.com/rails/globalid). Signed Global IDs are byte-compatible with the PHP
package's.

## Installation

```shell
cargo add globalid-laravel
```

Register the service provider in `src/app.rs`:

```rust,no_run
use laravel::Application;

Application::configure()
    .with_providers(|providers| {
        providers.add(globalid::GlobalIdServiceProvider);
    });
```

## Documentation

- [Installation](docs/installation.md)
- [Global IDs](docs/global-ids.md)
- [Signed Global IDs](docs/signed-global-ids.md)
- [Locating](docs/locating.md)

[SPEC.md](SPEC.md) records the design decisions.

### Security Vulnerabilities

Drop me an email at [tonysm@hey.com](mailto:tonysm@hey.com?subject=Security%20Vulnerability) if you want to report
security vulnerabilities.

### License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
