//! Reading what a unit replies, without filling in anything it did not say.
//!
//! The shapes are those of the official REST API document (January 2026, docs/design.ja.md
//! chapter 5.3): `GET /livestreams/0`, `GET /system/product`, and the notices of the
//! notification WebSocket. Until replies from a real unit are recorded (M0), the examples in
//! the tests are made from that document.
//!
//! - A field the unit did not send stays absent. Nothing becomes 0.
//! - A field sent with another type (or `null`) makes the whole reply unreadable, with the reason.
//!   It is not guessed.
//! - The unit's words (Streaming, Flushing...) are kept as the unit wrote them. A word not in
//!   the document is kept too, as [`UnitStatus::Unknown`].
//! - Fields Liveperch does not use (such as `effectiveVideoFormat`) are not read.
//! - A notice about any property other than `/livestreams/0` and `/system/product` is not read
//!   past its name. In particular the value of `/livestreams/0/activePlatform`, which holds the
//!   stream key, is skipped without being kept (Liveperch never subscribes to it anyway).

use serde::Deserialize;
use serde_json::{Map, Value};
use std::fmt;

/// The livestream's status, as the unit wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitStatus {
    Idle,
    Connecting,
    Streaming,
    Flushing,
    Interrupted,
    /// A word the official document does not list. Kept exactly as the unit wrote it.
    Unknown(String),
}

impl UnitStatus {
    /// The five words the official document lists. Anything else is [`UnitStatus::Unknown`].
    pub fn from_word(word: &str) -> UnitStatus {
        match word {
            "Idle" => UnitStatus::Idle,
            "Connecting" => UnitStatus::Connecting,
            "Streaming" => UnitStatus::Streaming,
            "Flushing" => UnitStatus::Flushing,
            "Interrupted" => UnitStatus::Interrupted,
            other => UnitStatus::Unknown(other.to_owned()),
        }
    }

    /// The word as the unit wrote it. Shown untranslated.
    pub fn word(&self) -> &str {
        match self {
            UnitStatus::Idle => "Idle",
            UnitStatus::Connecting => "Connecting",
            UnitStatus::Streaming => "Streaming",
            UnitStatus::Flushing => "Flushing",
            UnitStatus::Interrupted => "Interrupted",
            UnitStatus::Unknown(word) => word,
        }
    }
}

/// One reading of `/livestreams/0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Livestream {
    pub status: UnitStatus,
    /// The number the unit returned as `bitrate` (the document: "Current bitrate (bps)"). What it
    /// measures is not defined officially (docs/design.ja.md chapter 6.5): not a sending speed.
    pub bitrate: u64,
    /// Seconds. The document says it is absent while the livestream is idle.
    pub duration: Option<u64>,
    /// The cache usage in percent, as the unit returned it. Not marked as required in the
    /// document, so a unit may not send it. Never turned into seconds or bytes.
    pub cache: Option<u64>,
}

/// One reading of `/system/product`. The document marks none of these as required.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    pub device_name: Option<String>,
    pub product_name: Option<String>,
    pub software_version: Option<String>,
}

/// Why a reply was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// Not JSON, or JSON whose outer shape the reader could not take (the reason is serde's).
    Unreadable(String),
    /// JSON, but not a JSON object where the document has one.
    NotAnObject { at: &'static str },
    /// A field the document marks as required is missing.
    Missing { field: &'static str },
    /// A field is there with another type than the document's (`null` included).
    WrongType { field: &'static str, expected: &'static str },
    /// A WebSocket message of a type or action the document does not list.
    UnknownMessage { kind: String },
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Unreadable(e) => write!(f, "the reply could not be read: {e}"),
            ReadError::NotAnObject { at } => write!(f, "{at} is not a JSON object"),
            ReadError::Missing { field } => write!(f, "the reply has no {field}"),
            ReadError::WrongType { field, expected } => write!(f, "{field} is not {expected}"),
            ReadError::UnknownMessage { kind } => write!(f, "a WebSocket message the official document does not list: {kind}"),
        }
    }
}

impl std::error::Error for ReadError {}

/// Reads the reply to `GET /livestreams/0`.
pub fn livestream(text: &str) -> Result<Livestream, ReadError> {
    let value: Value = serde_json::from_str(text).map_err(|e| ReadError::Unreadable(e.to_string()))?;
    livestream_from(&value)
}

/// Reads the reply to `GET /system/product`.
pub fn product(text: &str) -> Result<Product, ReadError> {
    let value: Value = serde_json::from_str(text).map_err(|e| ReadError::Unreadable(e.to_string()))?;
    product_from(&value)
}

fn livestream_from(value: &Value) -> Result<Livestream, ReadError> {
    let fields = value.as_object().ok_or(ReadError::NotAnObject { at: "the reply" })?;
    let status = required(fields, "status")?;
    let status = status.as_str().ok_or(ReadError::WrongType { field: "status", expected: "a string" })?;
    let bitrate = required(fields, "bitrate")?;
    let bitrate = bitrate.as_u64().ok_or(ReadError::WrongType { field: "bitrate", expected: "a whole number of 0 or more" })?;
    Ok(Livestream {
        status: UnitStatus::from_word(status),
        bitrate,
        duration: optional_count(fields, "duration")?,
        cache: optional_count(fields, "cache")?,
    })
}

fn product_from(value: &Value) -> Result<Product, ReadError> {
    let fields = value.as_object().ok_or(ReadError::NotAnObject { at: "the reply" })?;
    Ok(Product {
        device_name: optional_text(fields, "deviceName")?,
        product_name: optional_text(fields, "productName")?,
        software_version: optional_text(fields, "softwareVersion")?,
    })
}

fn required<'a>(fields: &'a Map<String, Value>, field: &'static str) -> Result<&'a Value, ReadError> {
    fields.get(field).ok_or(ReadError::Missing { field })
}

/// Absent stays `None`. Present must be a whole number of 0 or more; `null` is not absent.
fn optional_count(fields: &Map<String, Value>, field: &'static str) -> Result<Option<u64>, ReadError> {
    match fields.get(field) {
        None => Ok(None),
        Some(v) => v.as_u64().map(Some).ok_or(ReadError::WrongType { field, expected: "a whole number of 0 or more" }),
    }
}

/// Absent stays `None`. Present must be a string; `null` is not absent.
fn optional_text(fields: &Map<String, Value>, field: &'static str) -> Result<Option<String>, ReadError> {
    match fields.get(field) {
        None => Ok(None),
        Some(v) => v.as_str().map(|s| Some(s.to_owned())).ok_or(ReadError::WrongType { field, expected: "a string" }),
    }
}

/// A message from the notification WebSocket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// `propertyValueChanged` for `/livestreams/0`.
    Livestream(Livestream),
    /// `propertyValueChanged` for `/system/product`.
    Product(Product),
    /// `propertyValueChanged` for another property. Only its name is read; its value is skipped.
    OtherProperty(String),
    /// The unit's answer to something Liveperch sent (`subscribe` and so on).
    Response {
        action: String,
        /// The document does not mark it as required.
        success: Option<bool>,
    },
}

/// The outer shape of every message, read first. `data.value` and `data.values` are not part of
/// it, so they are skipped without being kept, whatever property they belong to.
#[derive(Deserialize)]
struct Envelope {
    #[serde(rename = "type")]
    kind: Option<String>,
    data: Option<EnvelopeData>,
}

#[derive(Deserialize)]
struct EnvelopeData {
    action: Option<String>,
    property: Option<String>,
    success: Option<Value>,
}

/// The `/livestreams/0` and `/system/product` notices only, read in a second pass.
#[derive(Deserialize)]
struct WithValue {
    data: Map<String, Value>,
}

/// Reads one text message from the notification WebSocket.
pub fn notice(text: &str) -> Result<Notice, ReadError> {
    let envelope: Envelope = serde_json::from_str(text).map_err(|e| ReadError::Unreadable(e.to_string()))?;
    let kind = envelope.kind.ok_or(ReadError::Missing { field: "type" })?;
    let data = envelope.data.ok_or(ReadError::Missing { field: "data" })?;
    let action = data.action.ok_or(ReadError::Missing { field: "data.action" })?;
    match (kind.as_str(), action.as_str()) {
        ("event", "propertyValueChanged") => {
            let property = data.property.ok_or(ReadError::Missing { field: "data.property" })?;
            match property.as_str() {
                "/livestreams/0" => Ok(Notice::Livestream(livestream_from(&notice_value(text)?)?)),
                "/system/product" => Ok(Notice::Product(product_from(&notice_value(text)?)?)),
                _ => Ok(Notice::OtherProperty(property)),
            }
        }
        ("response", "subscribe" | "unsubscribe" | "listSubscriptions" | "listProperties") => {
            let success = match data.success {
                None => None,
                Some(Value::Bool(b)) => Some(b),
                Some(_) => return Err(ReadError::WrongType { field: "data.success", expected: "true or false" }),
            };
            Ok(Notice::Response { action, success })
        }
        _ => Err(ReadError::UnknownMessage { kind: format!("type {kind}, action {action}") }),
    }
}

fn notice_value(text: &str) -> Result<Value, ReadError> {
    let with: WithValue = serde_json::from_str(text).map_err(|e| ReadError::Unreadable(e.to_string()))?;
    // Keeps only `value`; a `null` value is not taken as a missing one.
    let mut data = with.data;
    data.remove("value").ok_or(ReadError::Missing { field: "data.value" })
}
