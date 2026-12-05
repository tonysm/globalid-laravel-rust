# Installation

Add the crate to your Laravel Rust application:

```shell
cargo add globalid-laravel
```

Code refers to it as `globalid`, whatever the package is called. Register the service provider in `src/app.rs`:

```rust,no_run
use laravel::Application;

Application::configure()
    .with_providers(|providers| {
        providers.add(globalid::GlobalIdServiceProvider);
    });
```

## Configuration

The provider loads the `GlobalIdConfig` section. Its fields can be set through environment variables, or changed in your
application's `with_config` callback:

| Field | Variable | Default | Means |
| --- | --- | --- | --- |
| `app_name` | `GLOBALID_APP_NAME` | `APP_NAME` | The app in new Global IDs, turned into a slug: `Rich Text Laravel` becomes `rich-text-laravel` |
| `expires_in` | — | one month | How long new Signed Global IDs last. `None` makes them last forever |

```rust,no_run
use globalid::GlobalIdConfig;
use laravel::Application;
use laravel::time::ToSpan;

Application::configure()
    .with_config(|config, _| {
        config.section_mut::<GlobalIdConfig>().expires_in = Some(7.days());
    });
```

The app name is the host of the URI, so it may only hold letters, digits and `-`. The application won't boot when the
slug of the configured name isn't valid.
