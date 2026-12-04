//! Registering units: which addresses may be read, and where on a unit Liveperch may ask.
//!
//! docs/design.ja.md, chapters 6.3 and 9:
//! - Liveperch talks only to the units a person registered, by IP address, inside the LAN.
//!   A name (host name) is refused, so no name lookup goes out.
//! - On a unit it asks only three places. [`Place`] lists them, and a URL to a unit can only be
//!   made from a [`Place`] ([`UnitAddress::read_url`]). There is no way to make a URL to
//!   `/livestreams/0/activePlatform`, where the stream key is.
//! - No field holds a stream key, a passphrase or a destination URL. The destination is the
//!   person's own note.
//!
//! This module only decides. It never talks to a unit.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use crate::store::{self, Loaded, Unreadable};
use std::path::Path;

/// How many units can be registered (decided 2026-12-04, docs/design.ja.md chapter 17).
pub const MAX_UNITS: usize = 4;

/// The places on a unit that Liveperch may ask. There are no others.
///
/// ```compile_fail
/// // There is no place for the stream settings, where the stream key is.
/// let place = liveperch_core::unit::Place::ActivePlatform;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    /// `GET /system/product`: the product name and the software version.
    SystemProduct,
    /// `GET /livestreams/0`: status, bitrate, cache and duration.
    Livestream,
    /// `GET /event/list`: what can be subscribed to.
    EventList,
}

impl Place {
    /// Every place, in the order above.
    pub const ALL: [Place; 3] = [Place::SystemProduct, Place::Livestream, Place::EventList];

    /// The path under the REST API's entry, as the official REST API document writes it.
    pub fn path(self) -> &'static str {
        match self {
            Place::SystemProduct => "/system/product",
            Place::Livestream => "/livestreams/0",
            Place::EventList => "/event/list",
        }
    }
}

/// The REST API's entry on a unit (official REST API document, January 2026). Plain `http://`,
/// as in every official example.
const API_ROOT: &str = "/control/api/v1";

/// A URL that Liveperch may send `GET` to. It can only be made by [`UnitAddress::read_url`], so
/// it always points to one of the three [`Place`]s on a registered unit.
///
/// ```compile_fail
/// // A URL cannot be written by hand.
/// let url = liveperch_core::unit::ReadUrl(String::from("http://192.168.1.5/control/api/v1/livestreams/0/activePlatform"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadUrl(String);

impl ReadUrl {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ReadUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An IP address inside the LAN. It can only be made by [`UnitAddress::parse`] or
/// [`UnitAddress::new`], which refuse everything else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnitAddress(IpAddr);

/// Why an address was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AddressRefusal {
    /// Nothing was written.
    Empty,
    /// A name such as `encoder.local`. Liveperch registers IP addresses only, so that it never
    /// asks a name server.
    Name,
    /// Not an IP address on its own (for example with `http://`, a port or a path).
    NotAnAddress,
    /// An address outside the LAN ranges that Liveperch accepts.
    OutsideLan,
    /// An IPv6 link-local address (`fe80::/10`). Not accepted for now: using one needs the
    /// network interface as well (`%eth0`), and that is not decided (asked in issue #6).
    Ipv6LinkLocal,
    /// An IPv4 address written as IPv6 (`::ffff:192.168.1.5`). Write it as IPv4.
    Ipv4AsIpv6,
}

impl fmt::Display for AddressRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            AddressRefusal::Empty => "no address was written",
            AddressRefusal::Name => "names are not accepted, only IP addresses",
            AddressRefusal::NotAnAddress => "this is not an IP address",
            AddressRefusal::OutsideLan => "this address is not inside the LAN",
            AddressRefusal::Ipv6LinkLocal => "IPv6 link-local addresses are not accepted",
            AddressRefusal::Ipv4AsIpv6 => "this is an IPv4 address written as IPv6; write it as IPv4",
        })
    }
}

impl std::error::Error for AddressRefusal {}

impl UnitAddress {
    /// Reads an address as a person typed it. Spaces around it are ignored.
    pub fn parse(text: &str) -> Result<UnitAddress, AddressRefusal> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AddressRefusal::Empty);
        }
        // An IPv6 address with its network interface (`fe80::1%eth0`): judge the address part.
        if let Some((ip, _interface)) = text.split_once('%') {
            if let Ok(ip) = ip.parse::<Ipv6Addr>() {
                return UnitAddress::new(IpAddr::V6(ip)).and(Err(AddressRefusal::NotAnAddress));
            }
        }
        match text.parse::<IpAddr>() {
            Ok(ip) => UnitAddress::new(ip),
            Err(_) if looks_like_a_name(text) => Err(AddressRefusal::Name),
            Err(_) => Err(AddressRefusal::NotAnAddress),
        }
    }

    /// Accepts the address only if it is inside the LAN (docs/design.ja.md chapter 9).
    pub fn new(ip: IpAddr) -> Result<UnitAddress, AddressRefusal> {
        match ip {
            IpAddr::V4(v4) if is_lan_v4(v4) => Ok(UnitAddress(ip)),
            IpAddr::V4(_) => Err(AddressRefusal::OutsideLan),
            IpAddr::V6(v6) if v6.to_ipv4_mapped().is_some() => Err(AddressRefusal::Ipv4AsIpv6),
            IpAddr::V6(v6) if is_link_local_v6(v6) => Err(AddressRefusal::Ipv6LinkLocal),
            IpAddr::V6(v6) if is_unique_local_v6(v6) => Ok(UnitAddress(ip)),
            IpAddr::V6(_) => Err(AddressRefusal::OutsideLan),
        }
    }

    pub fn ip(&self) -> IpAddr {
        self.0
    }

    /// The only way to make a URL to a unit.
    pub fn read_url(&self, place: Place) -> ReadUrl {
        let host = match self.0 {
            IpAddr::V4(v4) => v4.to_string(),
            IpAddr::V6(v6) => format!("[{v6}]"),
        };
        ReadUrl(format!("http://{host}{API_ROOT}{}", place.path()))
    }
}

/// The URLs Liveperch reads one unit at, every second (docs/design.ja.md chapter 6.2). The
/// WebSocket and `/event/list` are added after M0 (issue #2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitUrls {
    pub livestream: ReadUrl,
    pub product: ReadUrl,
}

impl UnitAddress {
    pub fn urls(&self) -> UnitUrls {
        UnitUrls { livestream: self.read_url(Place::Livestream), product: self.read_url(Place::SystemProduct) }
    }
}

/// For tests against the fake unit only: the three places on this PC (`127.0.0.1`) at `port`.
///
/// It exists only with the feature `test-on-this-pc`, which only the tests of `liveperch-client`
/// turn on. The app is built without it, so the app can never read this PC; the build in GitHub
/// Actions checks that (issue #11).
#[cfg(feature = "test-on-this-pc")]
pub fn urls_on_this_pc_for_tests(port: u16) -> UnitUrls {
    let url = |place: Place| ReadUrl(format!("http://127.0.0.1:{port}{API_ROOT}{}", place.path()));
    UnitUrls { livestream: url(Place::Livestream), product: url(Place::SystemProduct) }
}

impl fmt::Display for UnitAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 and 169.254.0.0/16.
fn is_lan_v4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168) || (a == 169 && b == 254)
}

/// fc00::/7, the IPv6 range for use inside a site (RFC 4193), like the private IPv4 ranges.
fn is_unique_local_v6(ip: Ipv6Addr) -> bool {
    ip.segments()[0] & 0xfe00 == 0xfc00
}

/// fe80::/10 (RFC 4291).
fn is_link_local_v6(ip: Ipv6Addr) -> bool {
    ip.segments()[0] & 0xffc0 == 0xfe80
}

/// Letters, digits, dots and hyphens, with at least one letter: what a host name looks like.
fn looks_like_a_name(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_alphabetic())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// One registered unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    /// The person's own name for it, such as "Main" or "Backup".
    pub name: String,
    pub address: UnitAddress,
    /// The person's own note on where the unit streams to. Liveperch does not read the
    /// destination from the unit, because the stream key is stored with it.
    pub destination_note: String,
}

/// Why a unit could not be added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RegisterRefusal {
    /// Already [`MAX_UNITS`] units.
    Full,
    /// Another registered unit has this address. Reading one unit twice would only double the
    /// requests it gets.
    SameAddress,
}

impl fmt::Display for RegisterRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegisterRefusal::Full => write!(f, "{MAX_UNITS} units are already registered"),
            RegisterRefusal::SameAddress => f.write_str("another unit has this address"),
        }
    }
}

impl std::error::Error for RegisterRefusal {}

/// The registered units, at most [`MAX_UNITS`], each with its own address.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Units {
    units: Vec<Unit>,
}

impl Units {
    pub fn list(&self) -> &[Unit] {
        &self.units
    }

    /// Already [`MAX_UNITS`]: no more can be added.
    pub fn is_full(&self) -> bool {
        self.units.len() >= MAX_UNITS
    }

    pub fn add(&mut self, unit: Unit) -> Result<(), RegisterRefusal> {
        if self.is_full() {
            return Err(RegisterRefusal::Full);
        }
        if self.units.iter().any(|u| u.address == unit.address) {
            return Err(RegisterRefusal::SameAddress);
        }
        self.units.push(unit);
        Ok(())
    }

    /// Changes the unit at `index`. Returns `None` when there is no unit there.
    pub fn replace(&mut self, index: usize, unit: Unit) -> Option<Result<(), RegisterRefusal>> {
        self.units.get(index)?;
        if self.units.iter().enumerate().any(|(i, u)| i != index && u.address == unit.address) {
            return Some(Err(RegisterRefusal::SameAddress));
        }
        self.units[index] = unit;
        Some(Ok(()))
    }

    /// Removes and returns the unit at `index`, if there is one.
    pub fn remove(&mut self, index: usize) -> Option<Unit> {
        (index < self.units.len()).then(|| self.units.remove(index))
    }
}

/// The version of the file's shape. A file with any other number is not read.
pub const FILE_FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnitsFile {
    format: u32,
    units: Vec<UnitInFile>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnitInFile {
    name: String,
    address: String,
    destination_note: String,
}

/// Why the text of the file of registered units was not read. Nothing in it is used then.
#[derive(Debug)]
pub enum LoadError {
    /// Not the shape Liveperch writes (broken JSON, a field it does not know, a missing field).
    Unreadable(String),
    /// Written by another version of the file's shape.
    UnknownFormat(u32),
    /// Unit number `index` (from 0) has an address Liveperch does not accept.
    Address { index: usize, refusal: AddressRefusal },
    /// The list itself breaks a rule (more than [`MAX_UNITS`], or the same address twice).
    Register { index: usize, refusal: RegisterRefusal },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Unreadable(e) => write!(f, "the file of units is not in a shape Liveperch knows: {e}"),
            LoadError::UnknownFormat(n) => write!(f, "the file of units has format {n}; this version reads format {FILE_FORMAT}"),
            LoadError::Address { index, refusal } => write!(f, "unit {} in the file: {refusal}", index + 1),
            LoadError::Register { index, refusal } => write!(f, "unit {} in the file: {refusal}", index + 1),
        }
    }
}

impl std::error::Error for LoadError {}

/// Reads the registered units. A missing file means no units yet. A file that cannot be read
/// is set aside and the last good copy is used (`store`); `state` says what happened.
pub fn load(path: &Path) -> Loaded<Units> {
    store::load(path, read)
}

/// The text of the file, read for `store`: a file from a newer Liveperch is told apart from a
/// damaged one.
fn read(text: &str) -> Result<Units, Unreadable> {
    from_json(text).map_err(|e| match e {
        LoadError::UnknownFormat(n) if n > FILE_FORMAT => Unreadable::Newer(n),
        e => Unreadable::Bad(e.to_string()),
    })
}

/// Reads the registered units from the text of the file.
pub fn from_json(text: &str) -> Result<Units, LoadError> {
    // Read the format first, so that a file from another version says so instead of failing on
    // a field this version does not know.
    #[derive(Deserialize)]
    struct FormatOnly {
        format: u32,
    }
    let format = serde_json::from_str::<FormatOnly>(text)
        .map_err(|e| LoadError::Unreadable(e.to_string()))?
        .format;
    if format != FILE_FORMAT {
        return Err(LoadError::UnknownFormat(format));
    }
    let file: UnitsFile = serde_json::from_str(text).map_err(|e| LoadError::Unreadable(e.to_string()))?;
    let mut units = Units::default();
    for (index, u) in file.units.into_iter().enumerate() {
        let address = UnitAddress::parse(&u.address).map_err(|refusal| LoadError::Address { index, refusal })?;
        let unit = Unit { name: u.name, address, destination_note: u.destination_note };
        units.add(unit).map_err(|refusal| LoadError::Register { index, refusal })?;
    }
    Ok(units)
}

/// The text Liveperch writes for the registered units.
pub fn to_json(units: &Units) -> String {
    let file = UnitsFile {
        format: FILE_FORMAT,
        units: units
            .list()
            .iter()
            .map(|u| UnitInFile {
                name: u.name.clone(),
                address: u.address.to_string(),
                destination_note: u.destination_note.clone(),
            })
            .collect(),
    };
    // Plain strings and numbers only, so turning them into JSON cannot fail.
    serde_json::to_string_pretty(&file).expect("the file of units is plain strings and numbers")
}

/// Saves the registered units. The text is written to a file next to it first and then moved
/// over it, so a crash in the middle never leaves half a file; the file it replaces is kept as
/// the copy (`store`).
pub fn save(path: &Path, units: &Units) -> Result<(), String> {
    store::save(path, &to_json(units), read)
}
