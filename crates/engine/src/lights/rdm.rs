//! RDM (ANSI E1.20): find fixtures on the DMX line, read what they are and
//! where they sit, flash them and move their start address. On top of that,
//! auto-patch matches found fixtures to fixture types and gives each a free
//! address.
//!
//! The protocol part works on any [`RdmPort`]; `dmx.rs` provides ports for
//! the ENTTEC DMX USB Pro (the app runs the discovery itself) and Art-Net
//! nodes (the node discovers and sends its table of devices).

use std::fmt;
use std::io;

use serde::{Deserialize, Serialize};

use super::fixture::{Channel, PatchedFixture, Profile};

/// The app's own RDM UID as a controller (ESTA prototype manufacturer range).
pub const CONTROLLER: Uid = Uid {
    manufacturer: 0x7ff0,
    device: 0x0000_4144,
};

/// Unique ID of an RDM device: 16-bit manufacturer and 32-bit device id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Uid {
    pub manufacturer: u16,
    pub device: u32,
}

impl Uid {
    pub const BROADCAST: Uid = Uid {
        manufacturer: 0xffff,
        device: 0xffff_ffff,
    };
    pub const MAX: Uid = Uid {
        manufacturer: 0xffff,
        device: 0xffff_fffe,
    };

    pub fn from_u64(v: u64) -> Self {
        Self {
            manufacturer: (v >> 32) as u16,
            device: v as u32,
        }
    }

    pub fn to_u64(self) -> u64 {
        ((self.manufacturer as u64) << 32) | self.device as u64
    }

    pub fn bytes(self) -> [u8; 6] {
        let m = self.manufacturer.to_be_bytes();
        let d = self.device.to_be_bytes();
        [m[0], m[1], d[0], d[1], d[2], d[3]]
    }

    pub fn from_bytes(b: &[u8]) -> Self {
        Self {
            manufacturer: u16::from_be_bytes([b[0], b[1]]),
            device: u32::from_be_bytes([b[2], b[3], b[4], b[5]]),
        }
    }
}

impl fmt::Display for Uid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04X}:{:08X}", self.manufacturer, self.device)
    }
}

impl std::str::FromStr for Uid {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let (m, d) = s
            .split_once(':')
            .ok_or_else(|| format!("not an RDM UID: {s}"))?;
        Ok(Self {
            manufacturer: u16::from_str_radix(m, 16).map_err(|_| format!("not an RDM UID: {s}"))?,
            device: u32::from_str_radix(d, 16).map_err(|_| format!("not an RDM UID: {s}"))?,
        })
    }
}

impl Serialize for Uid {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Uid {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

// ---------- packets ----------

pub const START_CODE: u8 = 0xcc;
pub const SUB_START_CODE: u8 = 0x01;

/// Command classes.
pub const DISCOVERY: u8 = 0x10;
pub const DISCOVERY_RESPONSE: u8 = 0x11;
pub const GET: u8 = 0x20;
pub const GET_RESPONSE: u8 = 0x21;
pub const SET: u8 = 0x30;
pub const SET_RESPONSE: u8 = 0x31;

/// Parameter ids used here.
pub const DISC_UNIQUE_BRANCH: u16 = 0x0001;
pub const DISC_MUTE: u16 = 0x0002;
pub const DISC_UN_MUTE: u16 = 0x0003;
pub const DEVICE_INFO: u16 = 0x0060;
pub const DEVICE_MODEL_DESCRIPTION: u16 = 0x0080;
pub const MANUFACTURER_LABEL: u16 = 0x0081;
pub const DEVICE_LABEL: u16 = 0x0082;
pub const DMX_PERSONALITY_DESCRIPTION: u16 = 0x00e1;
pub const DMX_START_ADDRESS: u16 = 0x00f0;
pub const IDENTIFY_DEVICE: u16 = 0x1000;

/// Response types.
pub const ACK: u8 = 0x00;
pub const ACK_TIMER: u8 = 0x01;
pub const NACK_REASON: u8 = 0x02;

/// One RDM message (request or response).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub destination: Uid,
    pub source: Uid,
    pub transaction: u8,
    /// Port id in requests, response type in responses.
    pub port_or_response: u8,
    pub message_count: u8,
    pub sub_device: u16,
    pub command_class: u8,
    pub pid: u16,
    pub data: Vec<u8>,
}

impl Message {
    /// A request from the app to `destination`.
    pub fn request(
        destination: Uid,
        transaction: u8,
        command_class: u8,
        pid: u16,
        data: Vec<u8>,
    ) -> Self {
        Self {
            destination,
            source: CONTROLLER,
            transaction,
            port_or_response: 1,
            message_count: 0,
            sub_device: 0,
            command_class,
            pid,
            data,
        }
    }

    /// Bytes on the wire, from the start code to the checksum.
    pub fn encode(&self) -> Vec<u8> {
        let len = 24 + self.data.len();
        let mut p = Vec::with_capacity(len + 2);
        p.push(START_CODE);
        p.push(SUB_START_CODE);
        p.push(len as u8);
        p.extend_from_slice(&self.destination.bytes());
        p.extend_from_slice(&self.source.bytes());
        p.push(self.transaction);
        p.push(self.port_or_response);
        p.push(self.message_count);
        p.extend_from_slice(&self.sub_device.to_be_bytes());
        p.push(self.command_class);
        p.extend_from_slice(&self.pid.to_be_bytes());
        p.push(self.data.len() as u8);
        p.extend_from_slice(&self.data);
        let sum = checksum(&p);
        p.extend_from_slice(&sum.to_be_bytes());
        p
    }

    /// Reads a message that starts with the start code; checks length and
    /// checksum.
    pub fn decode(b: &[u8]) -> io::Result<Self> {
        let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, format!("RDM: {m}"));
        if b.len() < 26 || b[0] != START_CODE || b[1] != SUB_START_CODE {
            return Err(bad("not an RDM message"));
        }
        let len = b[2] as usize;
        if len < 24 || b.len() < len + 2 || b[23] as usize != len - 24 {
            return Err(bad("wrong length"));
        }
        let sum = u16::from_be_bytes([b[len], b[len + 1]]);
        if checksum(&b[..len]) != sum {
            return Err(bad("wrong checksum"));
        }
        Ok(Self {
            destination: Uid::from_bytes(&b[3..9]),
            source: Uid::from_bytes(&b[9..15]),
            transaction: b[15],
            port_or_response: b[16],
            message_count: b[17],
            sub_device: u16::from_be_bytes([b[18], b[19]]),
            command_class: b[20],
            pid: u16::from_be_bytes([b[21], b[22]]),
            data: b[24..len].to_vec(),
        })
    }
}

fn checksum(b: &[u8]) -> u16 {
    b.iter().fold(0u16, |s, x| s.wrapping_add(*x as u16))
}

/// Answer of a device to DISC_UNIQUE_BRANCH: preamble, separator, the UID
/// with every byte sent twice (`| 0xaa`, `| 0x55`) and the checksum likewise.
pub fn encode_discovery_reply(uid: Uid) -> Vec<u8> {
    let mut p = vec![0xfe; 7];
    p.push(0xaa);
    let mut euid = Vec::with_capacity(12);
    for b in uid.bytes() {
        euid.push(b | 0xaa);
        euid.push(b | 0x55);
    }
    let sum = checksum(&euid).to_be_bytes();
    p.extend_from_slice(&euid);
    for b in sum {
        p.push(b | 0xaa);
        p.push(b | 0x55);
    }
    p
}

/// What came back for one DISC_UNIQUE_BRANCH request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Branch {
    /// Nobody in the range answered.
    Silent,
    /// Exactly one device answered.
    One(Uid),
    /// Several answered at once (or the reply was damaged).
    Collision,
}

/// Decodes the raw bytes received after DISC_UNIQUE_BRANCH.
pub fn decode_discovery_reply(b: &[u8]) -> Branch {
    if b.is_empty() {
        return Branch::Silent;
    }
    let Some(start) = b.iter().position(|x| *x == 0xaa) else {
        return Branch::Collision;
    };
    if b[..start].iter().any(|x| *x != 0xfe) || b.len() < start + 17 {
        return Branch::Collision;
    }
    let e = &b[start + 1..start + 17];
    let euid = &e[..12];
    let mut uid = [0u8; 6];
    for i in 0..6 {
        uid[i] = euid[2 * i] & euid[2 * i + 1];
    }
    let sum = u16::from_be_bytes([e[12] & e[13], e[14] & e[15]]);
    if sum != checksum(euid) {
        return Branch::Collision;
    }
    Branch::One(Uid::from_bytes(&uid))
}

/// Something that carries RDM to the fixtures (an interface).
pub trait RdmPort {
    /// Devices on the line: universe and UID.
    fn discover(&mut self) -> io::Result<Vec<(u16, Uid)>>;
    /// Sends a GET or SET request to a device in `universe` and returns the device's response (`None`
    /// for a broadcast or no answer).
    fn transact(&mut self, universe: u16, request: &Message) -> io::Result<Option<Message>>;
}

/// The low-level discovery steps of a port that talks raw RDM on the line.
pub trait RdmBus {
    fn unique_branch(&mut self, lower: Uid, upper: Uid) -> io::Result<Branch>;
    /// Mutes one device; true when it confirmed.
    fn mute(&mut self, uid: Uid) -> io::Result<bool>;
    fn unmute_all(&mut self) -> io::Result<()>;
}

/// Full discovery by binary search over the UID space (E1.20, 7.6).
pub fn discover_all(bus: &mut impl RdmBus) -> io::Result<Vec<Uid>> {
    bus.unmute_all()?;
    let mut found = Vec::new();
    // Ranges still to search; collisions split a range in two.
    let mut todo = vec![(0u64, Uid::MAX.to_u64())];
    let mut steps = 0;
    while let Some((lo, hi)) = todo.pop() {
        steps += 1;
        if steps > 20_000 {
            return Err(io::Error::other("RDM discovery did not finish"));
        }
        match bus.unique_branch(Uid::from_u64(lo), Uid::from_u64(hi))? {
            Branch::Silent => {}
            Branch::One(uid) => {
                if bus.mute(uid)? {
                    if !found.contains(&uid) {
                        found.push(uid);
                    }
                    // More devices may sit in the same range.
                    todo.push((lo, hi));
                } else if lo < hi {
                    split(&mut todo, lo, hi);
                }
            }
            Branch::Collision if lo < hi => split(&mut todo, lo, hi),
            // Two devices answer for one UID: nothing more to learn.
            Branch::Collision => {}
        }
    }
    found.sort();
    Ok(found)
}

fn split(todo: &mut Vec<(u64, u64)>, lo: u64, hi: u64) {
    let mid = lo + (hi - lo) / 2;
    todo.push((mid + 1, hi));
    todo.push((lo, mid));
}

// ---------- devices ----------

/// One DMX personality (mode) of a device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Personality {
    pub index: u8,
    pub footprint: u16,
    pub description: String,
}

/// What a fixture tells about itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub uid: Uid,
    pub manufacturer: String,
    pub model: String,
    pub label: String,
    pub model_id: u16,
    /// E1.20 product category, e.g. 0x0102 moving yoke, 0x0301 fog.
    pub category: u16,
    /// Number of DMX channels in the current personality.
    pub footprint: u16,
    /// Current personality (1-based); 0 = not reported.
    pub personality: u8,
    pub personalities: Vec<Personality>,
    /// DMX start address; 0 = none (device uses no channels).
    pub address: u16,
    /// Universe it was found on (Art-Net); 0 for USB.
    pub universe: u16,
}

impl Device {
    /// Name to show and to give the patched fixture.
    pub fn name(&self) -> String {
        if !self.label.trim().is_empty() {
            return self.label.trim().to_string();
        }
        let m = format!("{} {}", self.manufacturer.trim(), self.model.trim());
        if m.trim().is_empty() {
            format!("RDM {}", self.uid)
        } else {
            m.trim().to_string()
        }
    }
}

/// Talks to devices through a port: numbers transactions, checks replies.
pub struct Controller<'a> {
    port: &'a mut dyn RdmPort,
    transaction: u8,
    /// Universe of the device the next calls go to (Art-Net).
    pub universe: u16,
}

impl<'a> Controller<'a> {
    pub fn new(port: &'a mut dyn RdmPort) -> Self {
        Self {
            port,
            transaction: 0,
            universe: 0,
        }
    }

    pub fn discover(&mut self) -> io::Result<Vec<(u16, Uid)>> {
        self.port.discover()
    }

    fn call(&mut self, uid: Uid, class: u8, pid: u16, data: Vec<u8>) -> io::Result<Vec<u8>> {
        self.transaction = self.transaction.wrapping_add(1);
        let req = Message::request(uid, self.transaction, class, pid, data);
        let reply = self.port.transact(self.universe, &req)?.ok_or_else(|| {
            io::Error::new(io::ErrorKind::TimedOut, format!("{uid} did not answer"))
        })?;
        if reply.source != uid || reply.pid != pid || reply.command_class != class + 1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{uid}: unexpected answer"),
            ));
        }
        match reply.port_or_response {
            ACK => Ok(reply.data),
            ACK_TIMER => Err(io::Error::other(format!("{uid} is busy, try again"))),
            NACK_REASON => {
                let reason = reply
                    .data
                    .get(..2)
                    .map_or(0, |r| u16::from_be_bytes([r[0], r[1]]));
                Err(io::Error::other(format!(
                    "{uid} refused (reason {reason:#06x})"
                )))
            }
            other => Err(io::Error::other(format!("{uid}: response type {other}"))),
        }
    }

    fn text(&mut self, uid: Uid, pid: u16) -> String {
        self.call(uid, GET, pid, Vec::new())
            .map(|d| {
                String::from_utf8_lossy(&d)
                    .trim_end_matches('\0')
                    .trim()
                    .to_string()
            })
            .unwrap_or_default()
    }

    /// Reads DEVICE_INFO, the labels and the personalities of one device.
    pub fn device(&mut self, uid: Uid) -> io::Result<Device> {
        let info = self.call(uid, GET, DEVICE_INFO, Vec::new())?;
        if info.len() < 19 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{uid}: short DEVICE_INFO"),
            ));
        }
        let be = |i: usize| u16::from_be_bytes([info[i], info[i + 1]]);
        let mut d = Device {
            uid,
            universe: self.universe,
            model_id: be(2),
            category: be(4),
            footprint: be(10),
            personality: info[12],
            address: if be(14) == 0xffff { 0 } else { be(14) },
            ..Default::default()
        };
        d.manufacturer = self.text(uid, MANUFACTURER_LABEL);
        d.model = self.text(uid, DEVICE_MODEL_DESCRIPTION);
        d.label = self.text(uid, DEVICE_LABEL);
        for index in 1..=info[13].min(32) {
            if let Ok(p) = self.call(uid, GET, DMX_PERSONALITY_DESCRIPTION, vec![index]) {
                if p.len() >= 3 {
                    d.personalities.push(Personality {
                        index: p[0],
                        footprint: u16::from_be_bytes([p[1], p[2]]),
                        description: String::from_utf8_lossy(&p[3..])
                            .trim_end_matches('\0')
                            .trim()
                            .to_string(),
                    });
                }
            }
        }
        Ok(d)
    }

    pub fn identify(&mut self, uid: Uid, on: bool) -> io::Result<()> {
        self.call(uid, SET, IDENTIFY_DEVICE, vec![on as u8])
            .map(|_| ())
    }

    pub fn set_address(&mut self, uid: Uid, address: u16) -> io::Result<()> {
        if !(1..=512).contains(&address) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "address must be 1..512",
            ));
        }
        self.call(uid, SET, DMX_START_ADDRESS, address.to_be_bytes().to_vec())
            .map(|_| ())
    }
}

// ---------- auto-patch ----------

/// Which RDM device a fixture type is for (from the Open Fixture Library).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RdmModel {
    /// ESTA manufacturer id; unknown in a single OFL fixture file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<u16>,
    pub model: u16,
    /// RDM personality of this mode, if the library names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub personality: Option<u8>,
}

/// How a found device is patched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub device: Device,
    /// Fixture type; a new generic type when nothing matched.
    pub profile: Profile,
    pub matched: Match,
    /// Start address to use; 0 = no free space in the universe.
    pub address: u16,
    /// Index of the patched fixture that already sits there, if any.
    pub existing: Option<usize>,
}

/// Why a fixture type was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Match {
    /// The fixture already in the patch at this address.
    Patched,
    /// Same RDM model id (and personality).
    Model,
    /// Type name contains the model name, same channel count.
    Name,
    /// Nothing fits: a generic type with the right channel count.
    Generic,
}

fn words(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Best fixture type for a device, from the DJ's own types and the
/// built-in ones.
pub fn match_profile(d: &Device, profiles: &[Profile]) -> (Profile, Match) {
    let fits = |p: &&Profile| p.channels.len() == d.footprint as usize;
    let by_model = profiles.iter().filter(fits).find(|p| {
        p.rdm.as_ref().is_some_and(|r| {
            r.model == d.model_id
                && r.manufacturer.is_none_or(|m| m == d.uid.manufacturer)
                && r.personality.is_none_or(|x| x == d.personality)
        })
    });
    if let Some(p) = by_model {
        return (p.clone(), Match::Model);
    }
    let model = words(&d.model);
    if !model.is_empty() {
        if let Some(p) = profiles
            .iter()
            .filter(fits)
            .find(|p| words(&p.name).contains(&model))
        {
            return (p.clone(), Match::Name);
        }
    }
    let mode = d
        .personalities
        .iter()
        .find(|p| p.index == d.personality)
        .map(|p| p.description.clone())
        .filter(|s| !s.is_empty());
    let base = [d.manufacturer.trim(), d.model.trim()]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    let base = if base.is_empty() {
        format!("RDM {:04X}", d.model_id)
    } else {
        base
    };
    let name = match mode {
        Some(m) => format!("{base} ({m}, {} ch)", d.footprint),
        None => format!("{base} ({} ch)", d.footprint),
    };
    let mut p = Profile::new(&name, &vec![Channel::Other; d.footprint as usize]);
    p.description = "Found by RDM: set what each channel does, or import the fixture from the Open Fixture Library.".into();
    p.rdm = Some(RdmModel {
        manufacturer: Some(d.uid.manufacturer),
        model: d.model_id,
        personality: (d.personality > 0).then_some(d.personality),
    });
    (p, Match::Generic)
}

/// Plans the patch for found devices: keeps a device's address when it is
/// free, otherwise moves it to the first free gap of its universe. Fixtures
/// already patched at a device's address and with its channel count are
/// kept as they are.
pub fn plan(devices: &[Device], patch: &[PatchedFixture], profiles: &[Profile]) -> Vec<Proposal> {
    let mut taken: Vec<(u16, usize, usize)> = Vec::new(); // universe, first, end (exclusive)
    let mut out = Vec::new();
    let existing = |d: &Device| {
        patch.iter().position(|f| {
            f.universe == d.universe
                && f.address == d.address
                && f.profile.channels.len() == d.footprint as usize
        })
    };
    // Fixtures that are not RDM devices on the line keep their channels.
    for f in patch.iter() {
        if !devices
            .iter()
            .any(|d| existing(d).is_some_and(|i| std::ptr::eq(&patch[i], f)))
        {
            let a = f.address as usize;
            taken.push((f.universe, a, a + f.profile.channels.len()));
        }
    }
    let free = |taken: &[(u16, usize, usize)], u: u16, a: usize, n: usize| {
        a >= 1
            && a + n <= 513
            && !taken
                .iter()
                .any(|(tu, t0, t1)| *tu == u && a < *t1 && *t0 < a + n)
    };
    let mut order: Vec<&Device> = devices.iter().collect();
    order.sort_by_key(|d| (d.universe, d.address == 0, d.address, d.uid));
    for d in order {
        let n = d.footprint as usize;
        let mut address = d.address as usize;
        let ex = existing(d);
        if n > 0 && !free(&taken, d.universe, address, n) {
            address = (1..=513usize.saturating_sub(n))
                .find(|a| free(&taken, d.universe, *a, n))
                .unwrap_or(0);
        }
        if n == 0 {
            address = d.address as usize;
        }
        if address > 0 {
            taken.push((d.universe, address, address + n));
        }
        let (profile, matched) = match ex {
            Some(i) if address == d.address as usize => (patch[i].profile.clone(), Match::Patched),
            _ => match_profile(d, profiles),
        };
        out.push(Proposal {
            device: d.clone(),
            profile,
            matched,
            address: address as u16,
            existing: ex.filter(|_| address == d.address as usize),
        });
    }
    out
}

/// Applies a plan to the patch: adds new fixtures, keeps the existing ones
/// and adds generic fixture types to the DJ's own types.
pub fn apply(proposals: &[Proposal], patch: &mut Vec<PatchedFixture>, own: &mut Vec<Profile>) {
    for p in proposals {
        if p.existing.is_some() || p.address == 0 || p.device.footprint == 0 {
            continue;
        }
        if p.matched == Match::Generic && !own.iter().any(|o| o.name == p.profile.name) {
            own.push(p.profile.clone());
        }
        let base = p.device.name();
        let mut name = base.clone();
        let mut n = 2;
        while patch.iter().any(|f| f.name == name) {
            name = format!("{base} {n}");
            n += 1;
        }
        patch.push(PatchedFixture {
            name,
            profile: p.profile.clone(),
            universe: p.device.universe,
            address: p.address,
            ..Default::default()
        });
    }
}

// ---------- jobs run by the output loop ----------

/// Work for the RDM interface; the DMX output loop runs it between frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// Find all devices and read what they are.
    Scan,
    /// Flash a device (universe, UID) or stop flashing it.
    Identify(u16, Uid, bool),
    /// New start addresses: (universe, UID, address).
    SetAddresses(Vec<(u16, Uid, u16)>),
}

/// What the light settings show about RDM.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RdmState {
    /// A job is queued or running.
    pub busy: bool,
    /// A search has finished at least once.
    pub scanned: bool,
    pub devices: Vec<Device>,
    /// How each found device would be patched.
    pub proposals: Vec<Proposal>,
    pub identifying: Option<Uid>,
    /// The output cannot do RDM (sACN, Open DMX, off).
    pub unsupported: bool,
    pub error: Option<String>,
}

/// Runs one job and records the result in `state`.
pub fn run(port: &mut dyn RdmPort, job: &Job, state: &mut RdmState) {
    let mut c = Controller::new(port);
    let mut errors = Vec::new();
    match job {
        Job::Scan => {
            if let Some(uid) = state.identifying.take() {
                let u = state
                    .devices
                    .iter()
                    .find(|d| d.uid == uid)
                    .map_or(0, |d| d.universe);
                c.universe = u;
                let _ = c.identify(uid, false);
            }
            match c.discover() {
                Ok(found) => {
                    let mut devices = Vec::new();
                    for (u, uid) in found {
                        c.universe = u;
                        match c.device(uid) {
                            Ok(d) => devices.push(d),
                            Err(e) => errors.push(e.to_string()),
                        }
                    }
                    state.devices = devices;
                    state.scanned = true;
                }
                Err(e) => errors.push(e.to_string()),
            }
        }
        Job::Identify(u, uid, on) => {
            if let Some(old) = state.identifying.filter(|old| old != uid) {
                let ou = state
                    .devices
                    .iter()
                    .find(|d| d.uid == old)
                    .map_or(0, |d| d.universe);
                c.universe = ou;
                let _ = c.identify(old, false);
            }
            c.universe = *u;
            match c.identify(*uid, *on) {
                Ok(()) => state.identifying = on.then_some(*uid),
                Err(e) => {
                    state.identifying = None;
                    errors.push(e.to_string());
                }
            }
        }
        Job::SetAddresses(list) => {
            for (u, uid, address) in list {
                c.universe = *u;
                match c.set_address(*uid, *address) {
                    Ok(()) => {
                        if let Some(d) = state.devices.iter_mut().find(|d| d.uid == *uid) {
                            d.address = *address;
                        }
                    }
                    Err(e) => errors.push(e.to_string()),
                }
            }
        }
    }
    state.error = (!errors.is_empty()).then(|| errors.join("; "));
}

// ---------- simulated devices (tests and the demo) ----------

/// A fake DMX line with RDM devices; answers like real fixtures do.
#[derive(Debug, Clone, Default)]
pub struct SimulatedLine {
    pub devices: Vec<(Device, bool)>,
    pub identifying: Vec<Uid>,
}

impl SimulatedLine {
    pub fn new(devices: Vec<Device>) -> Self {
        Self {
            devices: devices.into_iter().map(|d| (d, false)).collect(),
            identifying: Vec::new(),
        }
    }

    fn respond(&mut self, req: &Message) -> Option<Message> {
        let i = self
            .devices
            .iter()
            .position(|(d, _)| d.uid == req.destination)?;
        let d = self.devices[i].0.clone();
        let ack = |data: Vec<u8>| Message {
            destination: req.source,
            source: d.uid,
            transaction: req.transaction,
            port_or_response: ACK,
            message_count: 0,
            sub_device: 0,
            command_class: req.command_class + 1,
            pid: req.pid,
            data,
        };
        match (req.command_class, req.pid) {
            (DISCOVERY, DISC_MUTE) => {
                self.devices[i].1 = true;
                Some(ack(vec![0, 0]))
            }
            (GET, DEVICE_INFO) => {
                let mut v = vec![1, 0];
                v.extend_from_slice(&d.model_id.to_be_bytes());
                v.extend_from_slice(&d.category.to_be_bytes());
                v.extend_from_slice(&[0, 0, 0, 1]);
                v.extend_from_slice(&d.footprint.to_be_bytes());
                v.push(d.personality);
                v.push(d.personalities.len() as u8);
                v.extend_from_slice(&d.address.to_be_bytes());
                v.extend_from_slice(&[0, 0, 0]);
                Some(ack(v))
            }
            (GET, MANUFACTURER_LABEL) => Some(ack(d.manufacturer.into_bytes())),
            (GET, DEVICE_MODEL_DESCRIPTION) => Some(ack(d.model.into_bytes())),
            (GET, DEVICE_LABEL) => Some(ack(d.label.into_bytes())),
            (GET, DMX_PERSONALITY_DESCRIPTION) => {
                let p = d
                    .personalities
                    .iter()
                    .find(|p| Some(&p.index) == req.data.first())?;
                let mut v = vec![p.index];
                v.extend_from_slice(&p.footprint.to_be_bytes());
                v.extend_from_slice(p.description.as_bytes());
                Some(ack(v))
            }
            (SET, DMX_START_ADDRESS) if req.data.len() == 2 => {
                self.devices[i].0.address = u16::from_be_bytes([req.data[0], req.data[1]]);
                Some(ack(Vec::new()))
            }
            (SET, IDENTIFY_DEVICE) => {
                self.identifying.retain(|u| *u != d.uid);
                if req.data.first() == Some(&1) {
                    self.identifying.push(d.uid);
                }
                Some(ack(Vec::new()))
            }
            _ => {
                let mut nack = ack(vec![0, 0]);
                nack.port_or_response = NACK_REASON;
                Some(nack)
            }
        }
    }
}

impl RdmBus for SimulatedLine {
    fn unique_branch(&mut self, lower: Uid, upper: Uid) -> io::Result<Branch> {
        let hits: Vec<Uid> = self
            .devices
            .iter()
            .filter(|(d, muted)| !muted && d.uid >= lower && d.uid <= upper)
            .map(|(d, _)| d.uid)
            .collect();
        Ok(match hits.as_slice() {
            [] => Branch::Silent,
            [one] => decode_discovery_reply(&encode_discovery_reply(*one)),
            _ => Branch::Collision,
        })
    }

    fn mute(&mut self, uid: Uid) -> io::Result<bool> {
        let req = Message::request(uid, 0, DISCOVERY, DISC_MUTE, Vec::new());
        Ok(self.respond(&req).is_some())
    }

    fn unmute_all(&mut self) -> io::Result<()> {
        for d in &mut self.devices {
            d.1 = false;
        }
        Ok(())
    }
}

impl RdmPort for SimulatedLine {
    fn discover(&mut self) -> io::Result<Vec<(u16, Uid)>> {
        Ok(discover_all(self)?.into_iter().map(|u| (0, u)).collect())
    }

    fn transact(&mut self, _universe: u16, request: &Message) -> io::Result<Option<Message>> {
        // Through the wire format, like a real interface.
        let req = Message::decode(&request.encode())?;
        self.respond(&req)
            .map(|m| Message::decode(&m.encode()))
            .transpose()
    }
}

/// A small made-up rig for the demo and tests: two moving heads, four pars
/// (two of them on the same address) and a hazer.
pub fn demo_devices() -> Vec<Device> {
    let dev =
        |device: u32, model: &str, model_id: u16, category: u16, footprint: u16, address: u16| {
            Device {
                uid: Uid {
                    manufacturer: 0x7a70,
                    device,
                },
                manufacturer: "Demo Lights".into(),
                model: model.into(),
                model_id,
                category,
                footprint,
                personality: 1,
                personalities: vec![Personality {
                    index: 1,
                    footprint,
                    description: format!("{footprint}-channel"),
                }],
                address,
                ..Default::default()
            }
        };
    vec![
        dev(0x0000_1001, "Spot 60", 0x0102, 0x0102, 7, 1),
        dev(0x0000_1002, "Spot 60", 0x0102, 0x0102, 7, 8),
        dev(0x0000_2001, "Par 4", 0x0201, 0x0101, 4, 20),
        dev(0x0000_2002, "Par 4", 0x0201, 0x0101, 4, 24),
        dev(0x0000_2003, "Par 4", 0x0201, 0x0101, 4, 28),
        dev(0x0000_2004, "Par 4", 0x0201, 0x0101, 4, 28),
        dev(0x0000_3001, "Hazer 2", 0x0301, 0x0301, 2, 1),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::fixture::builtin_profiles;

    #[test]
    fn message_round_trip_and_checksum() {
        let m = Message::request(
            Uid::from_u64(0x1234_5678_9abc),
            7,
            SET,
            DMX_START_ADDRESS,
            vec![0, 42],
        );
        let b = m.encode();
        assert_eq!(b[0], START_CODE);
        assert_eq!(b[2], 26); // 24 + 2 data bytes
        assert_eq!(b.len(), 28);
        assert_eq!(Message::decode(&b).unwrap(), m);
        let mut broken = b.clone();
        broken[25] ^= 1;
        assert!(Message::decode(&broken).is_err());
    }

    #[test]
    fn discovery_reply_encoding() {
        let uid = Uid::from_u64(0x7a70_0000_1001);
        assert_eq!(
            decode_discovery_reply(&encode_discovery_reply(uid)),
            Branch::One(uid)
        );
        // Fewer preamble bytes are allowed.
        assert_eq!(
            decode_discovery_reply(&encode_discovery_reply(uid)[5..]),
            Branch::One(uid)
        );
        assert_eq!(decode_discovery_reply(&[]), Branch::Silent);
        let mut garbled = encode_discovery_reply(uid);
        garbled[10] = 0;
        assert_eq!(decode_discovery_reply(&garbled), Branch::Collision);
    }

    #[test]
    fn uid_text() {
        let uid: Uid = "7A70:00001001".parse().unwrap();
        assert_eq!(uid.to_string(), "7A70:00001001");
        assert_eq!(serde_json::to_string(&uid).unwrap(), "\"7A70:00001001\"");
    }

    #[test]
    fn finds_every_device_by_binary_search() {
        let mut line = SimulatedLine::new(demo_devices());
        let found = discover_all(&mut line).unwrap();
        let mut want: Vec<Uid> = demo_devices().iter().map(|d| d.uid).collect();
        want.sort();
        assert_eq!(found, want);
    }

    #[test]
    fn reads_device_info_and_sets_address() {
        let mut line = SimulatedLine::new(demo_devices());
        let uid = demo_devices()[0].uid;
        let mut c = Controller::new(&mut line);
        let d = c.device(uid).unwrap();
        assert_eq!(d.model, "Spot 60");
        assert_eq!(d.footprint, 7);
        assert_eq!(d.address, 1);
        assert_eq!(d.personalities.len(), 1);
        c.set_address(uid, 100).unwrap();
        assert_eq!(c.device(uid).unwrap().address, 100);
        c.identify(uid, true).unwrap();
        assert!(c.set_address(uid, 600).is_err());
        assert!(c.device(Uid::from_u64(1)).is_err());
        assert_eq!(line.identifying, vec![uid]);
    }

    #[test]
    fn plan_moves_clashing_devices_and_matches_types() {
        let devices = demo_devices();
        let mut own = vec![Profile {
            rdm: Some(RdmModel {
                manufacturer: None,
                model: 0x0201,
                personality: Some(1),
            }),
            ..Profile::new(
                "Demo Par 4",
                &[Channel::Dimmer, Channel::Red, Channel::Green, Channel::Blue],
            )
        }];
        let mut profiles = own.clone();
        profiles.extend(builtin_profiles());
        let plan = plan(&devices, &[], &profiles);
        assert_eq!(plan.len(), devices.len());
        // No two fixtures share channels afterwards.
        let mut patch = Vec::new();
        apply(&plan, &mut patch, &mut own);
        assert_eq!(patch.len(), devices.len());
        assert!(super::super::fixture::overlaps(&patch).is_empty());
        assert!(patch.iter().all(|f| f.fits()));
        // Pars matched by model id, moving heads and hazer get generic types.
        let par = plan.iter().find(|p| p.device.model == "Par 4").unwrap();
        assert_eq!(
            (par.matched, par.profile.name.as_str()),
            (Match::Model, "Demo Par 4")
        );
        let spot = plan.iter().find(|p| p.device.model == "Spot 60").unwrap();
        assert_eq!(spot.matched, Match::Generic);
        assert_eq!(spot.profile.channels.len(), 7);
        assert!(own
            .iter()
            .any(|p| p.name == "Demo Lights Spot 60 (7-channel, 7 ch)"));
        // The spot at 1 keeps it; the hazer at 1 moves.
        assert_eq!(spot.address, 1);
        let hazer = plan.iter().find(|p| p.device.model == "Hazer 2").unwrap();
        assert_ne!(hazer.address, 1);
        // Unique names.
        assert!(patch.iter().any(|f| f.name == "Demo Lights Par 4 2"));
    }

    #[test]
    fn existing_fixture_at_the_address_is_kept() {
        let d = &demo_devices()[2]; // par at 20, 4 channels
        let patch = vec![PatchedFixture {
            name: "Par left".into(),
            profile: builtin_profiles()[2].clone(), // RGB par with dimmer (4 ch)
            universe: 0,
            address: 20,
            ..Default::default()
        }];
        let plan = plan(std::slice::from_ref(d), &patch, &builtin_profiles());
        assert_eq!(plan[0].matched, Match::Patched);
        assert_eq!(plan[0].existing, Some(0));
        let mut p = patch.clone();
        apply(&plan, &mut p, &mut Vec::new());
        assert_eq!(p, patch);
    }

    #[test]
    fn name_match_needs_same_channel_count() {
        let mut d = demo_devices()[0].clone();
        d.model = "Moving head, simple".into();
        let (p, m) = match_profile(&d, &builtin_profiles());
        assert_eq!(
            (m, p.name.as_str()),
            (Match::Name, "Moving head, simple (7 ch)")
        );
        d.footprint = 9;
        assert_eq!(match_profile(&d, &builtin_profiles()).1, Match::Generic);
    }

    #[test]
    fn jobs_scan_identify_and_readdress() {
        let mut line = SimulatedLine::new(demo_devices());
        let mut state = RdmState::default();
        run(&mut line, &Job::Scan, &mut state);
        assert!(state.scanned);
        assert_eq!(state.error, None);
        assert_eq!(state.devices.len(), demo_devices().len());
        let a = state.devices[0].uid;
        let b = state.devices[1].uid;
        run(&mut line, &Job::Identify(0, a, true), &mut state);
        run(&mut line, &Job::Identify(0, b, true), &mut state);
        // Only one device flashes at a time.
        assert_eq!(line.identifying, vec![b]);
        assert_eq!(state.identifying, Some(b));
        run(&mut line, &Job::SetAddresses(vec![(0, a, 300)]), &mut state);
        assert_eq!(state.devices[0].address, 300);
        run(
            &mut line,
            &Job::SetAddresses(vec![(0, Uid::from_u64(3), 5)]),
            &mut state,
        );
        assert!(state.error.is_some());
    }
}
