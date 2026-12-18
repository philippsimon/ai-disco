//! DMX outputs: Art-Net and sACN (E1.31) over the network, ENTTEC DMX USB
//! Pro and Open DMX (FTDI) over USB serial.

use std::collections::BTreeMap;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Duration;

use serde::{Deserialize, Serialize};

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
        Ok(())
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
}
