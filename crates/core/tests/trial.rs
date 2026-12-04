//! "Test" on the units screen (issue #13): how far Liveperch got, step by step.

use liveperch_core::trial::{Got, ProductShown, Reach, RestApi, Stream, Trial};

const PRODUCT: &str = r#"{"deviceName":"Example Live","productName":"Web Presenter HD","softwareVersion":"3.6"}"#;
const LIVE: &str = r#"{"status":"Streaming","bitrate":6000000,"duration":60,"cache":1}"#;

fn body(text: &str) -> Got {
    Got::Body(text.to_owned())
}

#[test]
fn all_three_steps_read() {
    let first = Trial::from_product(body(PRODUCT));
    assert!(first.wants_stream());
    assert!(!first.can_read, "not before the stream state is read");
    let t = first.with_stream(body(LIVE));
    assert_eq!(t.reach, Reach::Reached);
    assert_eq!(
        t.rest_api,
        RestApi::Answered { product: ProductShown { product_name: Some("Web Presenter HD".into()), software_version: Some("3.6".into()) } }
    );
    assert_eq!(t.stream, Stream::Read { status: "Streaming".into() });
    assert!(t.can_read);
}

#[test]
fn no_connection_tries_nothing_more() {
    let t = Trial::from_product(Got::NoConnection { detail: "Connection refused (os error 111)".into() });
    assert_eq!(t.reach, Reach::NoConnection { detail: "Connection refused (os error 111)".into() });
    assert_eq!(t.rest_api, RestApi::NotTried);
    assert!(!t.wants_stream());
    let t = t.with_stream(body(LIVE));
    assert_eq!(t.stream, Stream::NotTried, "a reply given anyway is not used");
    assert!(!t.can_read);
}

#[test]
fn no_reply_does_not_say_reached() {
    let t = Trial::from_product(Got::NoReply);
    assert_eq!(t.reach, Reach::NoReply);
    assert_eq!(t.rest_api, RestApi::NotTried);
    assert!(!t.wants_stream());
}

#[test]
fn not_found_stops_at_the_rest_api() {
    let t = Trial::from_product(Got::Status { code: 404, reason: Some("Not Found".into()) });
    assert_eq!(t.reach, Reach::Reached);
    assert_eq!(t.rest_api, RestApi::Status { code: 404, reason: Some("Not Found".into()) });
    assert!(!t.wants_stream());
    assert_eq!(t.stream, Stream::NotTried);
}

#[test]
fn not_implemented_still_goes_on_to_the_stream_state() {
    // The official document says a unit may answer 501 for the product.
    let t = Trial::from_product(Got::Status { code: 501, reason: Some("Not Implemented".into()) });
    assert_eq!(t.rest_api, RestApi::AnsweredWithoutProduct);
    assert!(t.wants_stream());
    assert!(t.with_stream(body(LIVE)).can_read);
}

#[test]
fn a_reply_in_another_shape_is_not_read() {
    let t = Trial::from_product(body("<html>router</html>"));
    assert_eq!(t.reach, Reach::Reached);
    assert!(matches!(t.rest_api, RestApi::NotReadable { .. }));
    assert!(!t.wants_stream());

    let t = Trial::from_product(body(PRODUCT)).with_stream(body(r#"{"bitrate":1}"#));
    assert!(matches!(t.stream, Stream::NotReadable { .. }));
    assert!(!t.can_read);
}

#[test]
fn the_stream_state_can_fail_on_its_own() {
    for (got, want) in [
        (Got::NoReply, Stream::NoReply),
        (Got::NoConnection { detail: "reset".into() }, Stream::NoConnection { detail: "reset".into() }),
        (Got::Status { code: 500, reason: None }, Stream::Status { code: 500, reason: None }),
    ] {
        let t = Trial::from_product(body(PRODUCT)).with_stream(got);
        assert_eq!(t.stream, want);
        assert!(!t.can_read);
    }
}

#[test]
fn a_word_outside_the_document_is_kept_as_written() {
    let t = Trial::from_product(body(PRODUCT)).with_stream(body(r#"{"status":"Warming","bitrate":0}"#));
    assert_eq!(t.stream, Stream::Read { status: "Warming".into() });
}

#[test]
fn the_window_gets_kinds_it_can_tell_apart() {
    let t = Trial::from_product(Got::Status { code: 404, reason: Some("Not Found".into()) });
    let json = serde_json::to_value(&t).unwrap();
    assert_eq!(json["reach"]["kind"], "reached");
    assert_eq!(json["rest_api"]["kind"], "status");
    assert_eq!(json["rest_api"]["code"], 404);
    assert_eq!(json["stream"]["kind"], "not_tried");
    assert_eq!(json["can_read"], false);
}
