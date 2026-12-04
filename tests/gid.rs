//! Ports the PHP package's `tests/URI/*` suites. The PHP tests use `App\Models\Person` as the model
//! name, which `urlencode` writes as `App%5CModels%5CPerson`, so these keep it to check the encoding.

use globalid::{Error, Gid, GidError};

const PERSON: &str = r"App\Models\Person";
const PERSON_GID: &str = "gid://laravel/App%5CModels%5CPerson/5";

// UriGidTest

#[test]
fn parsed() {
    let gid = Gid::parse(PERSON_GID).unwrap();

    assert_eq!(gid.app(), "laravel");
    assert_eq!(gid.model_name(), PERSON);
    assert_eq!(gid.model_id(), "5");
}

#[test]
fn allows_dash() {
    let gid = Gid::parse("gid://rich-text-laravel/User/5").unwrap();

    assert_eq!(gid.app(), "rich-text-laravel");
    assert_eq!(gid.model_name(), "User");
    assert_eq!(gid.model_id(), "5");
}

#[test]
fn new_writes_the_same_uri() {
    assert_eq!(Gid::new("laravel", PERSON, "5").unwrap().to_string(), PERSON_GID);
}

#[test]
fn new_validates_its_parts() {
    assert!(matches!(Gid::new("rich_text", "Person", "5"), Err(Error::InvalidApp(app)) if app == "rich_text"));
    assert!(matches!(Gid::new("", "Person", "5"), Err(Error::InvalidApp(_))));
    assert!(matches!(
        Gid::new("laravel", "", "5"),
        Err(Error::Gid(GidError::MissingPath))
    ));
    assert!(matches!(
        Gid::new("laravel", "Person", ""),
        Err(Error::Gid(GidError::MissingModelId))
    ));
}

#[test]
fn new_with_parts_in_the_wrong_order_writes_another_uri() {
    assert_ne!(Gid::new("Person", "5", "laravel").unwrap().to_string(), PERSON_GID);
}

#[test]
fn to_string() {
    let gid = Gid::parse(PERSON_GID).unwrap();

    assert_eq!(gid.to_string(), PERSON_GID);
    assert_eq!(format!("{gid}"), PERSON_GID);
    assert_eq!(PERSON_GID.parse::<Gid>().unwrap(), gid);
}

#[test]
fn equality() {
    let gid = Gid::parse(PERSON_GID).unwrap();

    assert_eq!(gid, Gid::parse(&gid.to_string()).unwrap());
    assert_ne!(gid, Gid::parse("gid://anotherapp/Person/5").unwrap());
}

// GIDValidationTest

#[test]
fn invalid_gids() {
    let cases = [
        ("gid:///Person/1", GidError::InvalidHost),
        ("gid://laravel/", GidError::MissingPath),
        ("gid://laravel", GidError::MissingPath),
        ("gid://laravel/Person", GidError::MissingModelId),
        ("gid://laravel/Person/1/2", GidError::MissingModelId),
        ("gid:///", GidError::InvalidHost),
        ("http://laravel/Person/123", GidError::BadUri),
        ("gyd://laravel/Person/123", GidError::BadUri),
        ("//laravel/Person/123", GidError::BadUri),
        ("", GidError::BadUri),
        ("gid://rich_text/Person/1", GidError::InvalidHost),
    ];

    for (gid, expected) in cases {
        assert_eq!(Gid::parse(gid), Err(expected), "{gid:?}");
    }
}

#[test]
fn surrounding_slashes_and_fragments_are_ignored() {
    let gid = Gid::parse("gid://laravel/Person/1/#fragment").unwrap();

    assert_eq!(gid.to_string(), "gid://laravel/Person/1");
}

#[test]
fn validates_app_names() {
    assert_eq!(Gid::validate_app("Rich-Text-1").unwrap(), "Rich-Text-1");

    for app in ["", "rich_text", "rich text", "app/x", "app?x", "app:80"] {
        assert!(matches!(Gid::validate_app(app), Err(Error::InvalidApp(_))), "{app:?}");
    }
}

// GIDParamsTest

#[test]
fn can_get_params() {
    let gid = Gid::new("laravel", PERSON, "5").unwrap().with_param("hello", "world");

    assert_eq!(gid.param("hello"), Some("world"));
    assert_eq!(gid.param("missing"), None);
}

#[test]
fn params_to_string() {
    let gid = Gid::new("laravel", PERSON, "5").unwrap().with_param("hello", "world");

    assert_eq!(gid.to_string(), format!("{PERSON_GID}?hello=world"));
}

#[test]
fn multi_value_params_keep_the_last_value() {
    let gid = Gid::parse("gid://laravel/Person/5?multi[]=one&multi[]=two").unwrap();

    assert_eq!(gid.params().collect::<Vec<_>>(), [("multi", "two")]);
}

#[test]
fn params_keep_their_order_and_encoding() {
    let gid = Gid::parse("gid://laravel/Person/5?b=2&a=1&b=3&q=a+b%26c&empty=").unwrap();

    assert_eq!(
        gid.params().collect::<Vec<_>>(),
        [("b", "3"), ("a", "1"), ("q", "a b&c"), ("empty", "")]
    );
    assert_eq!(gid.to_string(), "gid://laravel/Person/5?b=3&a=1&q=a+b%26c&empty=");
}

#[test]
fn with_param_replaces_in_place() {
    let gid = Gid::new("laravel", "Person", "5")
        .unwrap()
        .with_param("a", "1")
        .with_param("b", "2")
        .with_param("a", "3");

    assert_eq!(gid.to_string(), "gid://laravel/Person/5?a=3&b=2");
}

// GIDModelIdEncodingTest

#[test]
fn encodes_alphanumeric() {
    assert_eq!(
        Gid::new("laravel", PERSON, "John123").unwrap().to_string(),
        "gid://laravel/App%5CModels%5CPerson/John123"
    );
}

#[test]
fn encodes_non_alphanumeric() {
    assert_eq!(
        Gid::new("laravel", PERSON, "John Doe 123/Ipsum").unwrap().to_string(),
        "gid://laravel/App%5CModels%5CPerson/John+Doe+123%2FIpsum"
    );
}

#[test]
fn encodes_like_php_urlencode() {
    // `form_urlencoded` would keep `*` and `~` as they are. PHP's `urlencode` doesn't...
    assert_eq!(
        Gid::new("laravel", "Person", "a*b~c.d_e-f").unwrap().to_string(),
        "gid://laravel/Person/a%2Ab%7Ec.d_e-f"
    );
    assert_eq!(
        Gid::new("laravel", "Person", "café").unwrap().to_string(),
        "gid://laravel/Person/caf%C3%A9"
    );
}

#[test]
fn decodes_alphanumeric() {
    assert_eq!(
        Gid::parse("gid://laravel/Person/John123").unwrap().model_id(),
        "John123"
    );
}

#[test]
fn decodes_non_alphanumerics() {
    let gid = Gid::parse("gid://laravel/Person/John+Doe-Smith%2FJones").unwrap();

    assert_eq!(gid.model_id(), "John Doe-Smith/Jones");
}

#[test]
fn decoding_keeps_malformed_escapes() {
    assert_eq!(
        Gid::parse("gid://laravel/Person/100%25%zz%4").unwrap().model_id(),
        "100%%zz%4"
    );
}

#[test]
fn round_trips() {
    for id in ["1", "John Doe 123/Ipsum", "a+b", "100%", "café", "?#&="] {
        let gid = Gid::new("laravel", "Person", id).unwrap().with_param("k y", "v&lue");

        assert_eq!(Gid::parse(&gid.to_string()).unwrap(), gid, "{id:?}");
    }
}
