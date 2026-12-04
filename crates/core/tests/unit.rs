// Registering units (issue #6): only LAN addresses, never a name, at most four units, and URLs
// only to the three places Liveperch may read.

use liveperch_core::unit::{
    self, AddressRefusal, LoadError, Place, RegisterRefusal, Unit, UnitAddress, Units, MAX_UNITS,
};
use std::path::PathBuf;

fn unit(name: &str, address: &str) -> Unit {
    Unit {
        name: name.into(),
        address: UnitAddress::parse(address).unwrap(),
        destination_note: "Example Live".into(),
    }
}

#[test]
fn lan_addresses_are_accepted() {
    for text in [
        "10.0.0.1",
        "10.255.255.254",
        "172.16.0.1",
        "172.31.255.254",
        "192.168.0.1",
        "192.168.255.254",
        "169.254.0.1",
        "169.254.255.254",
        "fc00::1",
        "fd12:3456:789a::21",
        " 192.168.1.21 ",
    ] {
        assert!(UnitAddress::parse(text).is_ok(), "{text} should be accepted");
    }
}

#[test]
fn addresses_outside_the_lan_are_refused_with_the_reason() {
    for text in [
        "9.255.255.255",
        "11.0.0.1",
        "172.15.255.255",
        "172.32.0.1",
        "192.167.255.255",
        "192.169.0.1",
        "169.253.0.1",
        "8.8.8.8",
        "127.0.0.1",
        "0.0.0.0",
        "255.255.255.255",
        "224.0.0.1",
        "100.64.0.1",
        // The ranges used in documents, as in the mock-ups. Not a LAN.
        "192.0.2.21",
        "2001:db8::1",
        "::1",
        "::",
        "fe00::1",
    ] {
        assert_eq!(UnitAddress::parse(text), Err(AddressRefusal::OutsideLan), "{text}");
    }
}

#[test]
fn names_are_refused_with_the_reason() {
    for text in ["encoder.local", "web-presenter", "streaming-encoder-4k.example", "localhost"] {
        assert_eq!(UnitAddress::parse(text), Err(AddressRefusal::Name), "{text}");
    }
}

#[test]
fn other_writing_is_refused_with_the_reason() {
    assert_eq!(UnitAddress::parse(""), Err(AddressRefusal::Empty));
    assert_eq!(UnitAddress::parse("   "), Err(AddressRefusal::Empty));
    for text in [
        "http://192.168.1.21",
        "192.168.1.21:80",
        "192.168.1.21/control/api/v1",
        "192.168.1",
        "192.168.1.256",
        "[fd00::1]",
    ] {
        assert_eq!(UnitAddress::parse(text), Err(AddressRefusal::NotAnAddress), "{text}");
    }
}

#[test]
fn ipv6_link_local_and_ipv4_written_as_ipv6_are_refused_with_the_reason() {
    assert_eq!(UnitAddress::parse("fe80::1"), Err(AddressRefusal::Ipv6LinkLocal));
    assert_eq!(UnitAddress::parse("febf::1"), Err(AddressRefusal::Ipv6LinkLocal));
    assert_eq!(UnitAddress::parse("fe80::1%eth0"), Err(AddressRefusal::Ipv6LinkLocal));
    assert_eq!(UnitAddress::parse("fe80::1%3"), Err(AddressRefusal::Ipv6LinkLocal));
    assert_eq!(UnitAddress::parse("::ffff:192.168.1.21"), Err(AddressRefusal::Ipv4AsIpv6));
    // An interface may only follow a link-local address.
    assert_eq!(UnitAddress::parse("fd00::1%eth0"), Err(AddressRefusal::NotAnAddress));
}

#[test]
fn only_three_places_exist() {
    let paths: Vec<&str> = Place::ALL.iter().map(|p| p.path()).collect();
    assert_eq!(paths, ["/system/product", "/livestreams/0", "/event/list"]);
}

#[test]
fn urls_go_only_to_the_three_places() {
    let address = UnitAddress::parse("192.168.1.21").unwrap();
    let urls: Vec<String> = Place::ALL.iter().map(|p| address.read_url(*p).to_string()).collect();
    assert_eq!(
        urls,
        [
            "http://192.168.1.21/control/api/v1/system/product",
            "http://192.168.1.21/control/api/v1/livestreams/0",
            "http://192.168.1.21/control/api/v1/event/list",
        ]
    );
    for url in &urls {
        assert!(!url.contains("activePlatform"), "{url}");
    }
}

#[test]
fn ipv6_urls_put_the_address_in_brackets() {
    let address = UnitAddress::parse("fd12::21").unwrap();
    assert_eq!(address.read_url(Place::Livestream).as_str(), "http://[fd12::21]/control/api/v1/livestreams/0");
}

#[test]
fn a_fifth_unit_is_refused_with_the_reason() {
    let mut units = Units::default();
    for i in 1..=MAX_UNITS {
        assert!(!units.is_full());
        units.add(unit(&format!("Unit {i}"), &format!("192.168.1.{}", 20 + i))).unwrap();
    }
    assert!(units.is_full());
    assert_eq!(units.add(unit("Unit 5", "192.168.1.25")), Err(RegisterRefusal::Full));
    assert_eq!(units.list().len(), MAX_UNITS);
}

#[test]
fn the_same_address_is_not_registered_twice() {
    let mut units = Units::default();
    units.add(unit("Main", "192.168.1.21")).unwrap();
    units.add(unit("Backup", "192.168.1.22")).unwrap();
    assert_eq!(units.add(unit("Main again", "192.168.1.21")), Err(RegisterRefusal::SameAddress));
    assert_eq!(units.replace(1, unit("Backup", "192.168.1.21")), Some(Err(RegisterRefusal::SameAddress)));
    // Keeping its own address is not a clash.
    assert_eq!(units.replace(1, unit("Backup renamed", "192.168.1.22")), Some(Ok(())));
    assert_eq!(units.list()[1].name, "Backup renamed");
    assert_eq!(units.replace(5, unit("Nowhere", "192.168.1.29")), None);
}

#[test]
fn removing_frees_a_place() {
    let mut units = Units::default();
    for i in 1..=MAX_UNITS {
        units.add(unit(&format!("Unit {i}"), &format!("10.0.0.{i}"))).unwrap();
    }
    assert_eq!(units.remove(0).map(|u| u.name), Some("Unit 1".to_string()));
    assert_eq!(units.remove(9), None);
    units.add(unit("Unit 5", "10.0.0.5")).unwrap();
}

/// A fresh, empty folder for one test.
fn temp_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("liveperch-core-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_file_reads_back_what_was_saved() {
    let dir = temp_dir("roundtrip");
    let path = dir.join("units.json");
    let mut units = Units::default();
    units.add(unit("Main", "192.168.1.21")).unwrap();
    units.add(unit("Backup", "fd00::22")).unwrap();
    unit::save(&path, &units).unwrap();
    assert_eq!(unit::load(&path).unwrap(), units);
    // Saving again replaces the file, and no file is left beside it.
    units.remove(1);
    unit::save(&path, &units).unwrap();
    assert_eq!(unit::load(&path).unwrap(), units);
    let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, ["units.json"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn no_file_means_no_units() {
    let dir = temp_dir("missing");
    assert_eq!(unit::load(&dir.join("units.json")).unwrap(), Units::default());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_file_holds_only_name_address_and_note() {
    let mut units = Units::default();
    units.add(unit("Main", "192.168.1.21")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&unit::to_json(&units)).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "format": 1,
            "units": [{ "name": "Main", "address": "192.168.1.21", "destination_note": "Example Live" }]
        })
    );
}

#[test]
fn a_file_in_an_unknown_shape_is_not_read_and_says_why() {
    let cases = [
        ("not json", "Unreadable"),
        (r#"{"units": []}"#, "Unreadable"),
        (r#"{"format": 2, "units": [], "new_field": true}"#, "UnknownFormat(2)"),
        (r#"{"format": 1, "units": [], "stream_key": "x"}"#, "Unreadable"),
        (
            r#"{"format": 1, "units": [{"name": "Main", "address": "192.168.1.21", "destination_note": "", "key": "x"}]}"#,
            "Unreadable",
        ),
        (
            r#"{"format": 1, "units": [{"name": "Main", "address": "192.0.2.21", "destination_note": ""}]}"#,
            "Address { index: 0, refusal: OutsideLan }",
        ),
        (
            r#"{"format": 1, "units": [{"name": "Main", "address": "encoder.local", "destination_note": ""}]}"#,
            "Address { index: 0, refusal: Name }",
        ),
    ];
    for (text, expected) in cases {
        let error = unit::from_json(text).unwrap_err();
        assert!(format!("{error:?}").starts_with(expected), "{text}: got {error:?}");
        assert!(!error.to_string().is_empty());
    }

    let five: Vec<String> = (1..=5)
        .map(|i| format!(r#"{{"name": "Unit {i}", "address": "192.168.1.{i}", "destination_note": ""}}"#))
        .collect();
    let text = format!(r#"{{"format": 1, "units": [{}]}}"#, five.join(","));
    assert!(matches!(unit::from_json(&text), Err(LoadError::Register { index: 4, refusal: RegisterRefusal::Full })));

    let twice = r#"{"format": 1, "units": [
        {"name": "Main", "address": "192.168.1.21", "destination_note": ""},
        {"name": "Backup", "address": "192.168.1.21", "destination_note": ""}]}"#;
    assert!(matches!(
        unit::from_json(twice),
        Err(LoadError::Register { index: 1, refusal: RegisterRefusal::SameAddress })
    ));
}

#[test]
fn a_file_that_cannot_be_read_is_left_as_it_is() {
    let dir = temp_dir("unknown");
    let path = dir.join("units.json");
    let text = r#"{"format": 9, "units": []}"#;
    std::fs::write(&path, text).unwrap();
    assert!(matches!(unit::load(&path), Err(LoadError::UnknownFormat(9))));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    std::fs::remove_dir_all(&dir).unwrap();
}
