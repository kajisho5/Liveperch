//! "Test" on the units screen (issue #13; docs/design.ja.md chapters 6.2 and 6.4, mock-up
//! P5-Units): can Liveperch read this unit, and if not, how far did it get?
//!
//! Three steps, in order. A step that is not reached is "not tried", never "fine".
//! 1. [`Reach`]: did the unit's port 80 take the connection?
//! 2. [`RestApi`]: did `GET /system/product` answer the way the official REST API document says?
//! 3. [`Stream`]: did `GET /livestreams/0` give a stream state?
//!
//! What cannot be told is said so. With no reply within 3 seconds, Liveperch cannot tell whether
//! the connection was made, so [`Reach::NoReply`] does not say "reached".
//!
//! This module only judges what the client got. It never talks to a unit.

use crate::reading;
use serde::Serialize;

/// What one `GET` gave, as the client got it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Got {
    /// HTTP 200 with this body.
    Body(String),
    /// Another HTTP status. `reason` is the standard phrase for the code, if it has one.
    Status { code: u16, reason: Option<String> },
    /// The connection could not be made, or broke. `detail` is what the system said.
    NoConnection { detail: String },
    /// No reply within 3 seconds. Whether the connection was made is not known.
    NoReply,
}

/// Step 1: the connection to the unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reach {
    /// Port 80 answered (an HTTP reply came back).
    Reached,
    NoConnection { detail: String },
    /// No reply within 3 seconds: not known whether it was reached.
    NoReply,
}

/// The product, as `/system/product` gave it. The document marks neither field as required.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProductShown {
    pub product_name: Option<String>,
    pub software_version: Option<String>,
}

/// Step 2: the REST API, asked for the product name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RestApi {
    NotTried,
    Answered { product: ProductShown },
    /// HTTP 501: the official document says a unit may answer this here. The REST API is there,
    /// but did not give the product.
    AnsweredWithoutProduct,
    /// Another status than 200 or 501. For 404, the REST API may not be on the unit at all
    /// (software before 3.4, docs/design.ja.md chapter 6.4), or the address is another device.
    Status { code: u16, reason: Option<String> },
    /// A reply, but not in the shape of the official document.
    NotReadable { detail: String },
}

/// Step 3: the stream state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Stream {
    NotTried,
    /// The unit's own word (Idle, Streaming and so on), untranslated.
    Read { status: String },
    Status { code: u16, reason: Option<String> },
    NotReadable { detail: String },
    NoConnection { detail: String },
    NoReply,
}

/// The outcome of one test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trial {
    pub reach: Reach,
    pub rest_api: RestApi,
    pub stream: Stream,
    /// All three steps went through: Liveperch can read this unit.
    pub can_read: bool,
}

impl Trial {
    /// Judges the reply to `GET /system/product`, the first request of a test.
    pub fn from_product(got: Got) -> Trial {
        let (reach, rest_api) = match got {
            Got::NoConnection { detail } => (Reach::NoConnection { detail }, RestApi::NotTried),
            Got::NoReply => (Reach::NoReply, RestApi::NotTried),
            Got::Status { code: 501, .. } => (Reach::Reached, RestApi::AnsweredWithoutProduct),
            Got::Status { code, reason } => (Reach::Reached, RestApi::Status { code, reason }),
            Got::Body(text) => match reading::product(&text) {
                Ok(p) => (
                    Reach::Reached,
                    RestApi::Answered { product: ProductShown { product_name: p.product_name, software_version: p.software_version } },
                ),
                Err(e) => (Reach::Reached, RestApi::NotReadable { detail: e.to_string() }),
            },
        };
        Trial { reach, rest_api, stream: Stream::NotTried, can_read: false }
    }

    /// Whether to ask for the stream state next: only once the REST API has answered.
    pub fn wants_stream(&self) -> bool {
        matches!(self.rest_api, RestApi::Answered { .. } | RestApi::AnsweredWithoutProduct)
    }

    /// Judges the reply to `GET /livestreams/0`. Ignored unless [`Trial::wants_stream`].
    pub fn with_stream(mut self, got: Got) -> Trial {
        if !self.wants_stream() {
            return self;
        }
        self.stream = match got {
            Got::Body(text) => match reading::livestream(&text) {
                Ok(live) => Stream::Read { status: live.status.word().to_owned() },
                Err(e) => Stream::NotReadable { detail: e.to_string() },
            },
            Got::Status { code, reason } => Stream::Status { code, reason },
            Got::NoConnection { detail } => Stream::NoConnection { detail },
            Got::NoReply => Stream::NoReply,
        };
        self.can_read = matches!(self.stream, Stream::Read { .. });
        self
    }
}
