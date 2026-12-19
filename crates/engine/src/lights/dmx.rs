//! DMX outputs: Art-Net and sACN (E1.31) over the network, ENTTEC DMX USB
//! Pro and Open DMX (FTDI) over USB serial.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::rdm::{self, Branch, Message, RdmBus, RdmPort, Uid};

pub type Universes = BTreeMap<u16, [u8; 512]>;

/// Where DMX goes. Universe numbers in the patch start at 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum OutputConfig {
    #[default]
    Off,
    /// Art-Net to a node's IP, or a broadcast address like 2.255.255.255.
    ArtNet { target: String },
    /// sACN to a unicast IP, or multicast when empty.
    Sacn { target: String },
    /// ENTTEC DMX USB Pro (and compatibles) on a serial port; universe 0 only.
    EnttecPro { port: String },
    /// FTDI-based Open DMX cable; universe 0 only.
    OpenDmx { port: String },
}

pub trait DmxSink: Send {
    fn send(&mut self, universes: &Universes) -> std::io::Result<()>;
    /// RDM over this output, where the interface supports it.
    fn rdm(&mut self) -> Option<&mut dyn RdmPort> {
        None
    }
}

/// Opens the configured output; `Ok(None)` for `Off`.
pub fn open(cfg: &OutputConfig) -> std::io::Result<Option<Box<dyn DmxSink>>> {
    Ok(match cfg {
        OutputConfig::Off => None,
        OutputConfig::ArtNet { target } => Some(Box::new(ArtNet::new(target)?)),
        OutputConfig::Sacn { target } => Some(Box::new(Sacn::new(target)?)),
        OutputConfig::EnttecPro { port } => Some(Box::new(EnttecPro::new(port)?)),
        OutputConfig::OpenDmx { port } => Some(Box::new(OpenDmx::new(port)?)),
    })
}

/// Serial ports the DJ can choose for USB interfaces.
pub fn serial_ports() -> Vec<String> {
    serialport::available_ports()
        .map(|ps| ps.into_iter().map(|p| p.port_name).collect())
        .unwrap_or_default()
}

fn bad_input(msg: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, msg)
}

// ---------- Art-Net ----------

pub struct ArtNet {
    socket: UdpSocket,
    target: SocketAddr,
    sequence: u8,
    /// Universes sent last; RDM discovery asks the nodes for these.
    universes: Vec<u16>,
    /// RDM socket on port 6454 (nodes answer there), opened on first use.
    rdm: Option<UdpSocket>,
    /// Universe of each device found by RDM.
    found: BTreeMap<Uid, u16>,
}

impl ArtNet {
    pub fn new(target: &str) -> std::io::Result<Self> {
        let ip: Ipv4Addr = target
            .trim()
            .parse()
            .map_err(|_| bad_input(format!("not an IPv4 address: {target}")))?;
        let socket = UdpSocket::bind(("0.0.0.0", 0))?;
        socket.set_broadcast(true)?;
        Ok(Self {
            socket,
            target: SocketAddr::from((ip, 6454)),
            sequence: 0,
            universes: vec![0],
            rdm: None,
            found: BTreeMap::new(),
        })
    }
}

/// ArtDmx packet for one universe (15-bit port address).
pub fn artdmx_packet(universe: u16, sequence: u8, data: &[u8; 512]) -> Vec<u8> {
    let mut p = Vec::with_capacity(18 + 512);
    p.extend_from_slice(b"Art-Net\0");
    p.extend_from_slice(&0x5000u16.to_le_bytes()); // OpDmx
    p.extend_from_slice(&[0, 14]); // protocol version 14
    p.push(sequence);
    p.push(0); // physical
    p.push((universe & 0xff) as u8); // SubUni
    p.push(((universe >> 8) & 0x7f) as u8); // Net
    p.extend_from_slice(&512u16.to_be_bytes());
    p.extend_from_slice(data);
    p
}

impl DmxSink for ArtNet {
    fn send(&mut self, universes: &Universes) -> std::io::Result<()> {
        self.sequence = self.sequence.wrapping_add(1).max(1);
        for (u, data) in universes {
            self.socket
                .send_to(&artdmx_packet(*u, self.sequence, data), self.target)?;
        }
        if !universes.is_empty() {
            self.universes = universes.keys().copied().collect();
        }
        Ok(())
    }

    fn rdm(&mut self) -> Option<&mut dyn RdmPort> {
        Some(self)
    }
}

const ART_TOD_REQUEST: u16 = 0x8000;
const ART_TOD_DATA: u16 = 0x8100;
const ART_RDM: u16 = 0x8300;

fn art_header(op: u16) -> Vec<u8> {
    let mut p = Vec::with_capacity(64);
    p.extend_from_slice(b"Art-Net\0");
    p.extend_from_slice(&op.to_le_bytes());
    p.extend_from_slice(&[0, 14]);
    p
}

/// ArtTodRequest: asks nodes for their table of RDM devices of a universe.
pub fn art_tod_request(universe: u16) -> Vec<u8> {
    let mut p = art_header(ART_TOD_REQUEST);
    p.extend_from_slice(&[0; 9]); // filler 2, spare 7
    p.push(((universe >> 8) & 0x7f) as u8); // Net
    p.push(0); // TodFull
    p.push(1); // one address
    let mut addr = [0u8; 32];
    addr[0] = (universe & 0xff) as u8;
    p.extend_from_slice(&addr);
    p
}

/// ArtRdm carrying one RDM message to a universe.
pub fn art_rdm(universe: u16, m: &Message) -> Vec<u8> {
    let mut p = art_header(ART_RDM);
    p.push(1); // RDM version
    p.extend_from_slice(&[0; 8]); // filler, spare 7
    p.push(((universe >> 8) & 0x7f) as u8);
    p.push(0); // ArProcess
    p.push((universe & 0xff) as u8);
    p.extend_from_slice(&m.encode()[1..]); // without the start code
    p
}

/// Reads an Art-Net reply: TOD data gives (universe, UIDs), ArtRdm the RDM
/// message.
pub enum ArtReply {
    Tod(u16, Vec<Uid>),
    Rdm(Message),
}

pub fn parse_art_reply(b: &[u8]) -> Option<ArtReply> {
    if b.len() < 24 || &b[..8] != b"Art-Net\0" {
        return None;
    }
    let universe = |net: u8, addr: u8| ((net as u16 & 0x7f) << 8) | addr as u16;
    match u16::from_le_bytes([b[8], b[9]]) {
        ART_TOD_DATA if b.len() >= 28 => {
            let n = b[27] as usize;
            let uids = b[28..]
                .as_chunks::<6>()
                .0
                .iter()
                .take(n)
                .map(|c| Uid::from_bytes(c))
                .collect();
            Some(ArtReply::Tod(universe(b[21], b[23]), uids))
        }
        ART_RDM => {
            let mut m = vec![rdm::START_CODE];
            m.extend_from_slice(&b[24..]);
            Message::decode(&m).ok().map(ArtReply::Rdm)
        }
        _ => None,
    }
}

impl ArtNet {
    fn rdm_socket(&mut self) -> std::io::Result<&UdpSocket> {
        if self.rdm.is_none() {
            let s = UdpSocket::bind(("0.0.0.0", 6454)).map_err(|e| {
                std::io::Error::other(format!(
                    "RDM needs UDP port 6454, which another program uses ({e})"
                ))
            })?;
            s.set_broadcast(true)?;
            s.set_read_timeout(Some(Duration::from_millis(50)))?;
            self.rdm = Some(s);
        }
        Ok(self.rdm.as_ref().expect("just opened"))
    }

    /// Receives Art-Net replies until `until` returns true or the time is up.
    fn receive(
        &mut self,
        wait: Duration,
        mut until: impl FnMut(ArtReply) -> bool,
    ) -> std::io::Result<()> {
        let socket = self.rdm_socket()?.try_clone()?;
        let end = Instant::now() + wait;
        let mut buf = [0u8; 1500];
        while Instant::now() < end {
            match socket.recv_from(&mut buf) {
                Ok((n, _)) => {
                    if let Some(r) = parse_art_reply(&buf[..n]) {
                        if until(r) {
                            return Ok(());
                        }
                    }
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

impl RdmPort for ArtNet {
    fn discover(&mut self) -> std::io::Result<Vec<(u16, Uid)>> {
        let universes = self.universes.clone();
        let target = self.target;
        for u in &universes {
            self.rdm_socket()?.send_to(&art_tod_request(*u), target)?;
        }
        let mut found = BTreeMap::new();
        self.receive(Duration::from_secs(3), |r| {
            if let ArtReply::Tod(u, uids) = r {
                if universes.contains(&u) {
                    for uid in uids {
                        found.insert(uid, u);
                    }
                }
            }
            false
        })?;
        self.found = found.clone();
        Ok(found.into_iter().map(|(uid, u)| (u, uid)).collect())
    }

    fn transact(&mut self, universe: u16, request: &Message) -> std::io::Result<Option<Message>> {
        let universe = self
            .found
            .get(&request.destination)
            .copied()
            .unwrap_or(universe);
        let target = self.target;
        self.rdm_socket()?
            .send_to(&art_rdm(universe, request), target)?;
        if request.destination == Uid::BROADCAST {
            return Ok(None);
        }
        let mut reply = None;
        self.receive(Duration::from_secs(1), |r| match r {
            ArtReply::Rdm(m)
                if m.source == request.destination && m.transaction == request.transaction =>
            {
                reply = Some(m);
                true
            }
            _ => false,
        })?;
        Ok(reply)
    }
}

// ---------- sACN / E1.31 ----------

pub struct Sacn {
    socket: UdpSocket,
    unicast: Option<Ipv4Addr>,
    sequence: u8,
    cid: [u8; 16],
}

impl Sacn {
    pub fn new(target: &str) -> std::io::Result<Self> {
        let unicast = if target.trim().is_empty() {
            None
        } else {
            Some(
                target
                    .trim()
                    .parse()
                    .map_err(|_| bad_input(format!("not an IPv4 address: {target}")))?,
            )
        };
        let socket = UdpSocket::bind(("0.0.0.0", 0))?;
        socket.set_multicast_ttl_v4(4)?;
        let mut cid = [0u8; 16];
        getrandom::fill(&mut cid).map_err(|e| std::io::Error::other(e.to_string()))?;
        Ok(Self {
            socket,
            unicast,
            sequence: 0,
            cid,
        })
    }
}

/// E1.31 data packet. `universe` is the sACN universe (1-based).
pub fn e131_packet(universe: u16, sequence: u8, cid: &[u8; 16], data: &[u8; 512]) -> Vec<u8> {
    const LEN: u16 = 638;
    let flags_len = |len: u16| (0x7000 | len).to_be_bytes();
    let mut p = Vec::with_capacity(LEN as usize);
    // Root layer
    p.extend_from_slice(&0x0010u16.to_be_bytes());
    p.extend_from_slice(&0x0000u16.to_be_bytes());
    p.extend_from_slice(b"ASC-E1.17\0\0\0");
    p.extend_from_slice(&flags_len(LEN - 16));
    p.extend_from_slice(&0x0000_0004u32.to_be_bytes());
    p.extend_from_slice(cid);
    // Framing layer
    p.extend_from_slice(&flags_len(LEN - 38));
    p.extend_from_slice(&0x0000_0002u32.to_be_bytes());
    let mut name = [0u8; 64];
    name[..8].copy_from_slice(b"AI Disco");
    p.extend_from_slice(&name);
    p.push(100); // priority
    p.extend_from_slice(&0u16.to_be_bytes()); // sync address
    p.push(sequence);
    p.push(0); // options
    p.extend_from_slice(&universe.to_be_bytes());
    // DMP layer
    p.extend_from_slice(&flags_len(LEN - 115));
    p.push(0x02);
    p.push(0xa1);
    p.extend_from_slice(&0u16.to_be_bytes());
    p.extend_from_slice(&1u16.to_be_bytes());
    p.extend_from_slice(&513u16.to_be_bytes());
    p.push(0); // start code
    p.extend_from_slice(data);
    p
}

impl DmxSink for Sacn {
    fn send(&mut self, universes: &Universes) -> std::io::Result<()> {
        self.sequence = self.sequence.wrapping_add(1);
        for (u, data) in universes {
            let su = u + 1;
            let ip =
                self.unicast
                    .unwrap_or(Ipv4Addr::new(239, 255, (su >> 8) as u8, (su & 0xff) as u8));
            let packet = e131_packet(su, self.sequence, &self.cid, data);
            self.socket.send_to(&packet, (ip, 5568))?;
        }
        Ok(())
    }
}

// ---------- ENTTEC DMX USB Pro ----------

pub struct EnttecPro {
    port: Box<dyn serialport::SerialPort>,
}

impl EnttecPro {
    pub fn new(port: &str) -> std::io::Result<Self> {
        let port = serialport::new(port, 115_200)
            .timeout(Duration::from_millis(100))
            .open()
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        Ok(Self { port })
    }
}

/// "Output Only Send DMX Packet" (label 6) for the ENTTEC Pro widget.
pub fn enttec_pro_packet(data: &[u8; 512]) -> Vec<u8> {
    let len = 513u16;
    let mut p = Vec::with_capacity(518);
    p.push(0x7e);
    p.push(6);
    p.extend_from_slice(&len.to_le_bytes());
    p.push(0); // start code
    p.extend_from_slice(data);
    p.push(0xe7);
    p
}

impl DmxSink for EnttecPro {
    fn send(&mut self, universes: &Universes) -> std::io::Result<()> {
        let data = universes.get(&0).copied().unwrap_or([0; 512]);
        self.port.write_all(&enttec_pro_packet(&data))
    }

    fn rdm(&mut self) -> Option<&mut dyn RdmPort> {
        Some(self)
    }
}

/// A message to the ENTTEC Pro widget with any label.
pub fn enttec_frame(label: u8, data: &[u8]) -> Vec<u8> {
    let mut p = Vec::with_capacity(data.len() + 5);
    p.push(0x7e);
    p.push(label);
    p.extend_from_slice(&(data.len() as u16).to_le_bytes());
    p.extend_from_slice(data);
    p.push(0xe7);
    p
}

/// Labels of the ENTTEC Pro API used for RDM.
const ENTTEC_RECEIVED: u8 = 5;
const ENTTEC_SEND_RDM: u8 = 7;
const ENTTEC_SEND_RDM_DISCOVERY: u8 = 11;
const ENTTEC_RDM_TIMEOUT: u8 = 12;

/// Reads widget messages until one with label 5 (data received) or 12 (no
/// answer) arrives; `None` when nothing came in time. The status byte of
/// label 5 is removed.
pub fn read_enttec_reply(r: &mut impl Read, wait: Duration) -> std::io::Result<Option<Vec<u8>>> {
    let end = Instant::now() + wait;
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    while Instant::now() < end {
        match r.read(&mut byte) {
            Ok(0) => break,
            Ok(_) => buf.push(byte[0]),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                ) =>
            {
                continue
            }
            Err(e) => return Err(e),
        }
        // Drop bytes before a start delimiter.
        while !buf.is_empty() && buf[0] != 0x7e {
            buf.remove(0);
        }
        if buf.len() >= 4 {
            let len = u16::from_le_bytes([buf[2], buf[3]]) as usize;
            if buf.len() >= len + 5 {
                let label = buf[1];
                let data = buf[4..4 + len].to_vec();
                buf.drain(..len + 5);
                match label {
                    ENTTEC_RECEIVED if !data.is_empty() => {
                        // A status other than 0 means a damaged reception.
                        return Ok(Some(if data[0] == 0 {
                            data[1..].to_vec()
                        } else {
                            vec![0]
                        }));
                    }
                    ENTTEC_RDM_TIMEOUT => return Ok(None),
                    _ => {}
                }
            }
        }
    }
    Ok(None)
}

impl EnttecPro {
    fn rdm_send(&mut self, label: u8, m: &Message) -> std::io::Result<Option<Vec<u8>>> {
        self.port.clear(serialport::ClearBuffer::Input).ok();
        self.port.write_all(&enttec_frame(label, &m.encode()))?;
        read_enttec_reply(&mut self.port, Duration::from_millis(300))
    }
}

impl RdmBus for EnttecPro {
    fn unique_branch(&mut self, lower: Uid, upper: Uid) -> std::io::Result<Branch> {
        let mut data = lower.bytes().to_vec();
        data.extend_from_slice(&upper.bytes());
        let m = Message::request(
            Uid::BROADCAST,
            0,
            rdm::DISCOVERY,
            rdm::DISC_UNIQUE_BRANCH,
            data,
        );
        Ok(match self.rdm_send(ENTTEC_SEND_RDM_DISCOVERY, &m)? {
            None => Branch::Silent,
            Some(b) => rdm::decode_discovery_reply(&b),
        })
    }

    fn mute(&mut self, uid: Uid) -> std::io::Result<bool> {
        let m = Message::request(uid, 0, rdm::DISCOVERY, rdm::DISC_MUTE, Vec::new());
        Ok(self
            .rdm_send(ENTTEC_SEND_RDM, &m)?
            .and_then(|b| Message::decode(&b).ok())
            .is_some_and(|r| r.source == uid))
    }

    fn unmute_all(&mut self) -> std::io::Result<()> {
        let m = Message::request(
            Uid::BROADCAST,
            0,
            rdm::DISCOVERY,
            rdm::DISC_UN_MUTE,
            Vec::new(),
        );
        self.rdm_send(ENTTEC_SEND_RDM, &m).map(|_| ())
    }
}

impl RdmPort for EnttecPro {
    fn discover(&mut self) -> std::io::Result<Vec<(u16, Uid)>> {
        Ok(rdm::discover_all(self)?
            .into_iter()
            .map(|u| (0, u))
            .collect())
    }

    fn transact(&mut self, _universe: u16, request: &Message) -> std::io::Result<Option<Message>> {
        let reply = self.rdm_send(ENTTEC_SEND_RDM, request)?;
        if request.destination == Uid::BROADCAST {
            return Ok(None);
        }
        reply.map(|b| Message::decode(&b)).transpose()
    }
}

// ---------- Open DMX (FTDI) ----------

pub struct OpenDmx {
    port: Box<dyn serialport::SerialPort>,
}

impl OpenDmx {
    pub fn new(port: &str) -> std::io::Result<Self> {
        let port = serialport::new(port, 250_000)
            .stop_bits(serialport::StopBits::Two)
            .data_bits(serialport::DataBits::Eight)
            .parity(serialport::Parity::None)
            .timeout(Duration::from_millis(100))
            .open()
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        Ok(Self { port })
    }
}

impl DmxSink for OpenDmx {
    fn send(&mut self, universes: &Universes) -> std::io::Result<()> {
        let data = universes.get(&0).copied().unwrap_or([0; 512]);
        let err = |e: serialport::Error| std::io::Error::other(e.to_string());
        // DMX frame: break, mark-after-break, start code, 512 slots.
        self.port.set_break().map_err(err)?;
        std::thread::sleep(Duration::from_micros(110));
        self.port.clear_break().map_err(err)?;
        std::thread::sleep(Duration::from_micros(16));
        let mut frame = Vec::with_capacity(513);
        frame.push(0);
        frame.extend_from_slice(&data);
        self.port.write_all(&frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artdmx_layout() {
        let mut data = [0u8; 512];
        data[0] = 255;
        let p = artdmx_packet(0x0123, 7, &data);
        assert_eq!(p.len(), 530);
        assert_eq!(&p[0..8], b"Art-Net\0");
        assert_eq!(&p[8..10], &[0x00, 0x50]);
        assert_eq!(p[12], 7);
        assert_eq!(p[14], 0x23);
        assert_eq!(p[15], 0x01);
        assert_eq!(&p[16..18], &[0x02, 0x00]);
        assert_eq!(p[18], 255);
    }

    #[test]
    fn e131_layout() {
        let mut data = [0u8; 512];
        data[511] = 9;
        let p = e131_packet(1, 3, &[7; 16], &data);
        assert_eq!(p.len(), 638);
        assert_eq!(&p[4..16], b"ASC-E1.17\0\0\0");
        assert_eq!(&p[16..18], &[0x72, 0x6e]); // 0x7000 | 622
        assert_eq!(&p[38..40], &[0x72, 0x58]); // 0x7000 | 600
        assert_eq!(p[108], 100); // priority
        assert_eq!(p[111], 3); // sequence
        assert_eq!(&p[113..115], &[0, 1]); // universe
        assert_eq!(&p[115..117], &[0x72, 0x0b]); // 0x7000 | 523
        assert_eq!(&p[123..125], &[0x02, 0x01]); // 513 properties
        assert_eq!(p[125], 0); // start code
        assert_eq!(p[637], 9);
    }

    #[test]
    fn enttec_layout() {
        let p = enttec_pro_packet(&[1; 512]);
        assert_eq!(p.len(), 518);
        assert_eq!(&p[0..5], &[0x7e, 6, 0x01, 0x02, 0]);
        assert_eq!(p[517], 0xe7);
    }

    #[test]
    fn artnet_reaches_a_local_receiver() {
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let port = rx.local_addr().unwrap().port();
        let mut out = ArtNet::new("127.0.0.1").unwrap();
        out.target = SocketAddr::from(([127, 0, 0, 1], port));
        let mut u = Universes::new();
        u.insert(0, [42; 512]);
        out.send(&u).unwrap();
        let mut buf = [0u8; 600];
        let (n, _) = rx.recv_from(&mut buf).unwrap();
        assert_eq!(n, 530);
        assert_eq!(buf[18], 42);
    }

    #[test]
    fn art_tod_request_layout() {
        let p = art_tod_request(0x0123);
        assert_eq!(p.len(), 56);
        assert_eq!(&p[8..10], &[0x00, 0x80]);
        assert_eq!((p[21], p[22], p[23], p[24]), (0x01, 0, 1, 0x23));
    }

    #[test]
    fn art_rdm_and_tod_replies() {
        let uid = Uid::from_u64(0x7a70_0000_1001);
        let m = Message::request(uid, 9, rdm::GET, rdm::DEVICE_INFO, Vec::new());
        let p = art_rdm(0x0102, &m);
        assert_eq!(&p[8..10], &[0x00, 0x83]);
        assert_eq!((p[21], p[23], p[24]), (0x01, 0x02, rdm::SUB_START_CODE));
        match parse_art_reply(&p) {
            Some(ArtReply::Rdm(back)) => assert_eq!(back, m),
            _ => panic!("no RDM message"),
        }
        // ArtTodData with two UIDs on universe 0x0102.
        let mut tod = art_header(ART_TOD_DATA);
        tod.extend_from_slice(&[1, 1, 0, 0, 0, 0, 0, 0, 0, 0x01, 0, 0x02, 0, 2, 0, 2]);
        tod.extend_from_slice(&uid.bytes());
        tod.extend_from_slice(&Uid::from_u64(5).bytes());
        match parse_art_reply(&tod) {
            Some(ArtReply::Tod(u, uids)) => {
                assert_eq!(u, 0x0102);
                assert_eq!(uids, vec![uid, Uid::from_u64(5)]);
            }
            _ => panic!("no TOD"),
        }
    }

    #[test]
    fn enttec_rdm_replies() {
        let uid = Uid::from_u64(0x7a70_0000_1001);
        let reply =
            Message::request(uid, 1, rdm::GET_RESPONSE, rdm::DEVICE_INFO, vec![1, 2]).encode();
        let mut data = vec![0];
        data.extend_from_slice(&reply);
        let mut bytes = vec![0x13, 0x37]; // noise before the message
        bytes.extend(enttec_frame(ENTTEC_RECEIVED, &data));
        let got =
            read_enttec_reply(&mut std::io::Cursor::new(bytes), Duration::from_secs(1)).unwrap();
        assert_eq!(got.as_deref(), Some(reply.as_slice()));
        let timeout = enttec_frame(ENTTEC_RDM_TIMEOUT, &[]);
        assert_eq!(
            read_enttec_reply(&mut std::io::Cursor::new(timeout), Duration::from_secs(1)).unwrap(),
            None
        );
        let disc = rdm::encode_discovery_reply(uid);
        let mut data = vec![0];
        data.extend_from_slice(&disc);
        let got = read_enttec_reply(
            &mut std::io::Cursor::new(enttec_frame(ENTTEC_RECEIVED, &data)),
            Duration::from_secs(1),
        )
        .unwrap()
        .unwrap();
        assert_eq!(rdm::decode_discovery_reply(&got), Branch::One(uid));
    }
}
