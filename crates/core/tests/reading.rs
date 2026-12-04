//! Reading replies (issue #7). The examples are made from the official REST API document
//! (tests/fixtures/official-doc/README.md), not from a real unit yet.

use liveperch_core::reading::{self, Livestream, Notice, Product, ReadError, UnitStatus};

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/official-doc/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn streaming_reply_from_the_document() {
    let reading = reading::livestream(&fixture("livestream-streaming.json")).unwrap();
    assert_eq!(
        reading,
        Livestream { status: UnitStatus::Streaming, bitrate: 123_456_789, duration: Some(1234), cache: Some(7) }
    );
}

#[test]
fn idle_reply_has_no_duration_and_it_stays_absent() {
    let reading = reading::livestream(&fixture("livestream-idle.json")).unwrap();
    assert_eq!(reading.status, UnitStatus::Idle);
    assert_eq!(reading.duration, None, "an absent duration must not become 0");
    assert_eq!(reading.cache, Some(7));
}

#[test]
fn a_reply_without_cache_keeps_cache_absent() {
    let reading = reading::livestream(r#"{"status":"Streaming","bitrate":5000000,"duration":61}"#).unwrap();
    assert_eq!(reading.cache, None, "an absent cache must not become 0");
    assert_eq!(reading.duration, Some(61));
}

#[test]
fn zero_is_kept_as_zero() {
    let reading = reading::livestream(r#"{"status":"Streaming","bitrate":0,"duration":0,"cache":0}"#).unwrap();
    assert_eq!((reading.bitrate, reading.duration, reading.cache), (0, Some(0), Some(0)));
}

#[test]
fn the_five_words_of_the_document() {
    for word in ["Idle", "Connecting", "Streaming", "Flushing", "Interrupted"] {
        let reading = reading::livestream(&format!(r#"{{"status":"{word}","bitrate":1}}"#)).unwrap();
        assert!(!matches!(reading.status, UnitStatus::Unknown(_)), "{word}");
        assert_eq!(reading.status.word(), word);
    }
}

#[test]
fn an_unknown_status_is_kept_word_for_word() {
    for word in ["Paused", "streaming", "STREAMING", ""] {
        let reading = reading::livestream(&format!(r#"{{"status":"{word}","bitrate":1}}"#)).unwrap();
        assert_eq!(reading.status, UnitStatus::Unknown(word.to_owned()));
        assert_eq!(reading.status.word(), word);
    }
}

#[test]
fn broken_json_is_not_read() {
    for text in ["", "{", r#"{"status":"Streaming","bitrate":1"#, "<html>Not Found</html>"] {
        assert!(matches!(reading::livestream(text), Err(ReadError::Unreadable(_))), "{text:?}");
    }
}

#[test]
fn required_fields_must_be_there() {
    assert_eq!(reading::livestream(r#"{"bitrate":1}"#), Err(ReadError::Missing { field: "status" }));
    assert_eq!(reading::livestream(r#"{"status":"Idle"}"#), Err(ReadError::Missing { field: "bitrate" }));
}

#[test]
fn other_types_are_not_guessed() {
    let cases = [
        (r#"{"status":1,"bitrate":1}"#, "status"),
        (r#"{"status":"Idle","bitrate":"1"}"#, "bitrate"),
        (r#"{"status":"Idle","bitrate":-1}"#, "bitrate"),
        (r#"{"status":"Idle","bitrate":1.5}"#, "bitrate"),
        (r#"{"status":"Idle","bitrate":1,"cache":null}"#, "cache"),
        (r#"{"status":"Idle","bitrate":1,"cache":"7"}"#, "cache"),
        (r#"{"status":"Idle","bitrate":1,"duration":null}"#, "duration"),
    ];
    for (text, field) in cases {
        assert!(
            matches!(reading::livestream(text), Err(ReadError::WrongType { field: f, .. }) if f == field),
            "{text}"
        );
    }
    assert_eq!(reading::livestream("[]"), Err(ReadError::NotAnObject { at: "the reply" }));
}

#[test]
fn fields_liveperch_does_not_use_are_ignored() {
    let reading = reading::livestream(r#"{"status":"Idle","bitrate":1,"effectiveVideoFormat":7,"somethingNew":true}"#).unwrap();
    assert_eq!(reading.status, UnitStatus::Idle);
}

#[test]
fn product_from_the_document() {
    assert_eq!(
        reading::product(&fixture("product.json")).unwrap(),
        Product {
            device_name: Some("Example Live".into()),
            product_name: Some("Blackmagic Streaming Encoder HD".into()),
            software_version: Some("3.4".into()),
        }
    );
}

#[test]
fn product_fields_are_not_required_but_not_guessed() {
    assert_eq!(
        reading::product("{}").unwrap(),
        Product { device_name: None, product_name: None, software_version: None }
    );
    assert!(matches!(reading::product(r#"{"softwareVersion":3.4}"#), Err(ReadError::WrongType { field: "softwareVersion", .. })));
    assert!(matches!(reading::product("{"), Err(ReadError::Unreadable(_))));
}

#[test]
fn livestream_notice() {
    let expected = reading::livestream(&fixture("livestream-streaming.json")).unwrap();
    assert_eq!(reading::notice(&fixture("notice-livestream.json")).unwrap(), Notice::Livestream(expected));
}

#[test]
fn a_livestream_notice_is_read_with_the_same_rules() {
    let text = r#"{"type":"event","data":{"action":"propertyValueChanged","property":"/livestreams/0","value":{"status":"Busy","bitrate":2}}}"#;
    let Notice::Livestream(reading) = reading::notice(text).unwrap() else { panic!("not a livestream notice") };
    assert_eq!(reading.status, UnitStatus::Unknown("Busy".into()));
    assert_eq!((reading.duration, reading.cache), (None, None));

    let null_value = r#"{"type":"event","data":{"action":"propertyValueChanged","property":"/livestreams/0","value":null}}"#;
    assert_eq!(reading::notice(null_value), Err(ReadError::NotAnObject { at: "the reply" }));
    let no_value = r#"{"type":"event","data":{"action":"propertyValueChanged","property":"/livestreams/0"}}"#;
    assert_eq!(reading::notice(no_value), Err(ReadError::Missing { field: "data.value" }));
}

#[test]
fn product_notice() {
    let text = r#"{"type":"event","data":{"action":"propertyValueChanged","property":"/system/product","value":{"softwareVersion":"3.5"}}}"#;
    let Notice::Product(product) = reading::notice(text).unwrap() else { panic!("not a product notice") };
    assert_eq!(product.software_version.as_deref(), Some("3.5"));
}

#[test]
fn the_stream_key_notice_is_not_read_past_its_name() {
    // Liveperch never subscribes to this. If it arrives anyway, only the property's name is kept.
    let text = r#"{"type":"event","data":{"action":"propertyValueChanged","property":"/livestreams/0/activePlatform","value":{"platform":"Example Live","key":"example-key-not-real","passphrase":"example-passphrase"}}}"#;
    let notice = reading::notice(text).unwrap();
    assert_eq!(notice, Notice::OtherProperty("/livestreams/0/activePlatform".into()));
    let kept = format!("{notice:?}");
    assert!(!kept.contains("example-key-not-real") && !kept.contains("example-passphrase"));
}

#[test]
fn response_to_subscribe() {
    assert_eq!(
        reading::notice(&fixture("response-subscribe.json")).unwrap(),
        Notice::Response { action: "subscribe".into(), success: Some(true) }
    );
    let failed = r#"{"type":"response","data":{"action":"subscribe","success":false}}"#;
    assert_eq!(reading::notice(failed).unwrap(), Notice::Response { action: "subscribe".into(), success: Some(false) });
    let no_success = r#"{"type":"response","data":{"action":"listSubscriptions"}}"#;
    assert_eq!(reading::notice(no_success).unwrap(), Notice::Response { action: "listSubscriptions".into(), success: None });
}

#[test]
fn messages_outside_the_document_are_refused_with_a_reason() {
    assert!(matches!(
        reading::notice(r#"{"type":"event","data":{"action":"somethingElse"}}"#),
        Err(ReadError::UnknownMessage { .. })
    ));
    assert!(matches!(
        reading::notice(r#"{"type":"hello","data":{"action":"subscribe"}}"#),
        Err(ReadError::UnknownMessage { .. })
    ));
    assert_eq!(reading::notice(r#"{"data":{"action":"subscribe"}}"#), Err(ReadError::Missing { field: "type" }));
    assert_eq!(
        reading::notice(r#"{"type":"event","data":{"action":"propertyValueChanged"}}"#),
        Err(ReadError::Missing { field: "data.property" })
    );
    assert!(matches!(reading::notice("not json"), Err(ReadError::Unreadable(_))));
}
