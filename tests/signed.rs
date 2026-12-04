//! Ports the PHP package's `SignedGlobalId*Test`, `Verifier*Test` and the signed cases of
//! `GlobalLocatorTest`. The `verifier` option was dropped, so `SignedGlobalIdVerifierTest` isn't
//! ported, and key rotation is checked against tokens the PHP package signed
//! (`tests/fixtures/signed_global_ids.json`).

mod common;

use globalid::{Error, GlobalId, GlobalIdConfig, GlobalIdentification, SignedGlobalId};
use laravel::model::{create, model};
use laravel::testing::prelude::*;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::Deserialize;

#[model(table = "people")]
pub struct Person {
    pub id: i64,
    pub name: String,
}

#[model(table = "people", morph = "member")]
pub struct Member {
    pub id: i64,
    pub name: String,
}

async fn person() -> Person {
    create!(Person { name: "Taylor" }).await.unwrap()
}

fn start_of_day(app: &Application) {
    app.travel_to(laravel::now().start_of_day().unwrap());
}

fn error(result: Result<SignedGlobalId, Error>) -> Error {
    result.expect_err("the Signed Global ID shouldn't verify")
}

// SignedGlobalIdTest

#[laravel::test(app = common::create)]
async fn to_string_parses_back(_app: Application) {
    let person = person().await;
    let sgid = person.to_signed_global_id();

    let parsed = SignedGlobalId::parse(&sgid.to_string()).unwrap();

    assert_eq!(parsed, sgid);
    assert_eq!(parsed.global_id(), &person.to_global_id());
    assert_eq!(parsed.global_id().model_id(), person.id.to_string());
    assert_eq!(parsed.global_id().model_name(), "person");
}

#[laravel::test(app = common::create)]
async fn value_equality(_app: Application) {
    let person = person().await;

    assert_eq!(person.to_signed_global_id(), person.to_sgid());
    assert_eq!(person.to_signed_global_id().global_id(), &person.to_global_id());
}

#[laravel::test(app = common::create)]
async fn to_param_is_the_token(_app: Application) {
    let sgid = person().await.to_signed_global_id().never_expires();

    assert_eq!(sgid.to_param(), sgid.to_string());
}

#[laravel::test(app = common::create)]
async fn tokens_are_the_php_format(_app: Application) {
    let token = person().await.to_signed_global_id().never_expires().to_string();
    let (encoded, signature) = token.split_once("--").unwrap();

    assert_eq!(signature.len(), 64);
    assert!(
        signature
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );

    use base64::Engine;
    let json = base64::engine::general_purpose::STANDARD.decode(encoded).unwrap();

    assert_eq!(
        String::from_utf8(json).unwrap(),
        r#"{"sgid":"gid:\/\/laravel\/person\/1","purpose":"default","expires_at":null}"#
    );
}

#[laravel::test(app = common::create)]
async fn tampered_tokens_dont_verify(_app: Application) {
    let token = person().await.to_signed_global_id().to_string();
    let (encoded, signature) = token.split_once("--").unwrap();
    let other = create!(Person { name: "Jess" })
        .await
        .unwrap()
        .to_signed_global_id()
        .to_string();
    let (other_encoded, _) = other.split_once("--").unwrap();

    for token in [
        format!("{other_encoded}--{signature}"),
        format!("{encoded}--{}", "0".repeat(64)),
        format!("{encoded}--"),
        format!("{encoded}--{signature}--{signature}"),
        encoded.to_owned(),
        "gid://laravel/person/1".to_owned(),
        String::new(),
    ] {
        assert!(
            matches!(error(SignedGlobalId::parse(&token)), Error::InvalidSignature),
            "{token:?}"
        );
    }
}

// SignedGlobalIdCustomParamsTest

#[laravel::test(app = common::create)]
async fn custom_params(_app: Application) {
    let sgid = person().await.to_signed_global_id().with_param("hello", "world");

    assert_eq!(sgid.global_id().param("hello"), Some("world"));

    let parsed = SignedGlobalId::parse(&sgid.to_string()).unwrap();

    assert_eq!(parsed.global_id().param("hello"), Some("world"));
    assert_eq!(parsed, sgid);
}

#[laravel::test(app = common::create)]
async fn custom_app(_app: Application) {
    let sgid = person().await.to_signed_global_id().with_app("foo").unwrap();

    assert_eq!(
        SignedGlobalId::parse(&sgid.to_string()).unwrap().global_id().app(),
        "foo"
    );
}

// SignedGlobalIdPurposeTest

#[laravel::test(app = common::create)]
async fn sign_with_purpose(_app: Application) {
    let person = person().await;
    let sgid = person.to_signed_global_id().for_purpose("login");

    assert_eq!(sgid.purpose(), "login");
    assert_eq!(person.to_signed_global_id().purpose(), SignedGlobalId::DEFAULT_PURPOSE);

    let parsed = SignedGlobalId::parse_for(&sgid.to_string(), "login").unwrap();
    assert_eq!(parsed.purpose(), "login");
}

#[laravel::test(app = common::create)]
async fn parse_fails_when_purpose_mismatch(_app: Application) {
    let person = person().await;
    let login = person.to_signed_global_id().for_purpose("login").to_string();
    let default = person.to_signed_global_id().to_string();

    assert!(matches!(error(SignedGlobalId::parse(&login)), Error::WrongPurpose));
    assert!(matches!(
        error(SignedGlobalId::parse_for(&login, "signup")),
        Error::WrongPurpose
    ));
    assert!(matches!(
        error(SignedGlobalId::parse_for(&default, "login")),
        Error::WrongPurpose
    ));
}

#[laravel::test(app = common::create)]
async fn equal_only_with_same_purpose(_app: Application) {
    let person = person().await;

    assert_eq!(
        person.to_signed_global_id().for_purpose("login"),
        person.to_signed_global_id().for_purpose("login")
    );
    assert_ne!(
        person.to_signed_global_id().for_purpose("login"),
        person.to_signed_global_id().for_purpose("like_button")
    );
    assert_ne!(
        person.to_signed_global_id().for_purpose("login"),
        person.to_signed_global_id()
    );
}

// SignedGlobalIdExpirationTest

#[laravel::test(app = common::create)]
async fn expires_in_a_month_by_default(app: Application) {
    start_of_day(&app);
    let sgid = person().await.to_signed_global_id();

    assert_eq!(sgid.expiration(), Some(laravel::now().plus(1.month()).timestamp()));

    let token = sgid.to_string();

    // A month is 28 to 31 days...
    app.travel(27.days());
    assert!(SignedGlobalId::parse(&token).is_ok());

    app.travel(5.days());
    assert!(matches!(error(SignedGlobalId::parse(&token)), Error::Expired));
}

fn expiring_in_an_hour() -> Application {
    common::configure()
        .with_config(|config, _| {
            config.section_mut::<GlobalIdConfig>().expires_in = Some(1.hour());
        })
        .create()
}

#[laravel::test(app = expiring_in_an_hour)]
async fn expiration_defaults_to_the_configuration(app: Application) {
    start_of_day(&app);
    let token = person().await.to_signed_global_id().to_string();

    app.travel(59.minutes());
    assert!(SignedGlobalId::parse(&token).is_ok());

    app.travel(2.minutes());
    assert!(matches!(error(SignedGlobalId::parse(&token)), Error::Expired));
}

#[laravel::test(app = expiring_in_an_hour)]
async fn expires_in_overrides_the_configuration(app: Application) {
    start_of_day(&app);
    let token = person().await.to_signed_global_id().expires_in(2.hours()).to_string();

    app.travel(60.minutes());
    assert!(SignedGlobalId::parse(&token).is_ok());

    app.travel(62.minutes());
    assert!(matches!(error(SignedGlobalId::parse(&token)), Error::Expired));
}

#[laravel::test(app = expiring_in_an_hour)]
async fn expiring_in_less_than_a_second_is_not_expired(app: Application) {
    start_of_day(&app);
    let token = person().await.to_signed_global_id().expires_in(1.second()).to_string();

    app.travel(500.milliseconds());
    assert!(SignedGlobalId::parse(&token).is_ok());

    app.travel(2.seconds());
    assert!(matches!(error(SignedGlobalId::parse(&token)), Error::Expired));
}

#[laravel::test(app = expiring_in_an_hour)]
async fn never_expires_turns_off_expiration(app: Application) {
    start_of_day(&app);
    let sgid = person().await.to_signed_global_id().never_expires();
    let token = sgid.to_string();

    assert_eq!(sgid.expiration(), None);

    app.travel(1.hour());
    assert!(SignedGlobalId::parse(&token).is_ok());

    app.travel(10.years());
    assert!(SignedGlobalId::parse(&token).is_ok());
}

#[laravel::test(app = common::create)]
async fn expires_at(app: Application) {
    start_of_day(&app);
    let end_of_day = laravel::now().end_of_day().unwrap().timestamp();
    let sgid = person().await.to_signed_global_id().expires_at(end_of_day);

    assert_eq!(sgid.expiration(), Some(end_of_day));

    let token = sgid.to_string();
    assert!(SignedGlobalId::parse(&token).is_ok());

    app.travel(1.day());
    assert!(matches!(error(SignedGlobalId::parse(&token)), Error::Expired));
}

fn never_expiring() -> Application {
    common::configure()
        .with_config(|config, _| {
            config.section_mut::<GlobalIdConfig>().expires_in = None;
        })
        .create()
}

#[laravel::test(app = never_expiring)]
async fn the_configuration_can_turn_off_expiration(app: Application) {
    let sgid = person().await.to_signed_global_id();

    assert_eq!(sgid.expiration(), None);

    let token = sgid.to_string();
    app.travel(100.years());
    assert!(SignedGlobalId::parse(&token).is_ok());
}

// GlobalLocatorTest: the signed cases

#[laravel::test(app = common::create)]
async fn by_sgid(_app: Application) {
    let person = person().await;

    let found: Person = person.to_signed_global_id().locate().await.unwrap().unwrap();

    assert_eq!(found.id, person.id);
}

#[laravel::test(app = common::create)]
async fn by_sgid_of_another_model_returns_none(_app: Application) {
    assert!(
        person()
            .await
            .to_signed_global_id()
            .locate::<Member>()
            .await
            .unwrap()
            .is_none()
    );
}

#[laravel::test(app = common::create)]
async fn by_sgid_string(_app: Application) {
    let person = person().await;
    let token = person.to_signed_global_id().to_string();

    assert_eq!(
        SignedGlobalId::find::<Person>(&token).await.unwrap().unwrap().id,
        person.id
    );
}

#[laravel::test(app = common::create)]
async fn by_valid_purpose_returns_right_model(_app: Application) {
    let person = person().await;
    let token = person.to_signed_global_id().for_purpose("login").to_string();

    let found = SignedGlobalId::find::<Person>(&token)
        .for_purpose("login")
        .await
        .unwrap();

    assert_eq!(found.unwrap().id, person.id);
}

#[laravel::test(app = common::create)]
async fn by_invalid_purpose_returns_none(_app: Application) {
    let token = person().await.to_signed_global_id().for_purpose("login").to_string();

    assert!(SignedGlobalId::find::<Person>(&token).await.unwrap().is_none());
    assert!(
        SignedGlobalId::find::<Person>(&token)
            .for_purpose("signup")
            .await
            .unwrap()
            .is_none()
    );
}

#[laravel::test(app = common::create)]
async fn by_non_sgid_returns_none(_app: Application) {
    let gid = person().await.to_global_id();

    for token in ["This is not a SGID".to_owned(), gid.to_string(), gid.to_param()] {
        assert!(SignedGlobalId::find::<Person>(token).await.unwrap().is_none());
    }
}

#[laravel::test(app = common::create)]
async fn by_expired_sgid_returns_none(app: Application) {
    let token = person().await.to_signed_global_id().expires_in(1.hour()).to_string();

    app.travel(2.hours());

    assert!(SignedGlobalId::find::<Person>(token).await.unwrap().is_none());
}

#[laravel::test(app = common::create)]
async fn by_sgid_of_another_app_fails(_app: Application) {
    let token = person()
        .await
        .to_signed_global_id()
        .with_app("foo")
        .unwrap()
        .to_string();

    assert!(SignedGlobalId::find::<Person>(token).await.is_err());
}

// PHP compatibility and key rotation (SignedGlobalIdKeyRotationTest, VerifierKeyRotationTest)

#[derive(Deserialize)]
struct Fixtures {
    app_key: String,
    previous_key: String,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    sgid: String,
    purpose: String,
    expires_at: Option<Timestamp>,
    signed_with_previous_key: bool,
    token: String,
}

fn fixtures() -> Fixtures {
    serde_json::from_str(include_str!("fixtures/signed_global_ids.json")).unwrap()
}

fn with_keys(previous_keys: &str) -> Application {
    common::configure()
        .with_env("APP_KEY", fixtures().app_key)
        .with_env("APP_PREVIOUS_KEYS", previous_keys)
        .create()
}

fn rotated() -> Application {
    with_keys(&fixtures().previous_key)
}

fn rotated_twice() -> Application {
    with_keys(&format!(
        "base64:c29tZS1vdGhlci1rZXktdGhhdC1kb2VzbnQtbWF0Y2g=,{}",
        fixtures().previous_key
    ))
}

fn not_rotated() -> Application {
    with_keys("")
}

#[laravel::test(app = rotated)]
async fn verifies_tokens_the_php_package_signed(_app: Application) {
    for case in fixtures().cases {
        let sgid = SignedGlobalId::parse_for(&case.token, &case.purpose).unwrap();

        assert_eq!(sgid.global_id().to_string(), case.sgid);
        assert_eq!(sgid.purpose(), case.purpose);
        assert_eq!(sgid.expiration(), case.expires_at);
    }
}

#[laravel::test(app = rotated)]
async fn signs_the_same_tokens_as_the_php_package(_app: Application) {
    for case in fixtures()
        .cases
        .into_iter()
        .filter(|case| !case.signed_with_previous_key)
    {
        let sgid = SignedGlobalId::new(GlobalId::parse(&case.sgid).unwrap()).for_purpose(&case.purpose);
        let sgid = match case.expires_at {
            Some(expires_at) => sgid.expires_at(expires_at),
            None => sgid.never_expires(),
        };

        assert_eq!(sgid.to_string(), case.token, "{}", case.sgid);
    }
}

#[laravel::test(app = rotated)]
async fn new_tokens_are_signed_with_the_current_key(_app: Application) {
    let case = fixtures()
        .cases
        .into_iter()
        .find(|case| case.signed_with_previous_key)
        .unwrap();

    let resigned = SignedGlobalId::parse(&case.token).unwrap().to_string();

    assert_ne!(resigned, case.token);
    assert!(SignedGlobalId::parse(&resigned).is_ok());
}

#[laravel::test(app = rotated_twice)]
async fn handles_multiple_previous_keys(_app: Application) {
    for case in fixtures().cases {
        assert!(
            SignedGlobalId::parse_for(&case.token, &case.purpose).is_ok(),
            "{}",
            case.sgid
        );
    }
}

#[laravel::test(app = not_rotated)]
async fn tokens_signed_with_unknown_keys_dont_verify(_app: Application) {
    for case in fixtures().cases {
        let result = SignedGlobalId::parse_for(&case.token, &case.purpose);

        if case.signed_with_previous_key {
            assert!(matches!(error(result), Error::InvalidSignature));
        } else {
            assert!(result.is_ok());
        }
    }
}

#[laravel::test(app = common::create)]
async fn tokens_signed_with_another_app_key_dont_verify(_app: Application) {
    for case in fixtures().cases {
        assert!(matches!(
            error(SignedGlobalId::parse_for(&case.token, &case.purpose)),
            Error::InvalidSignature
        ));
    }
}
