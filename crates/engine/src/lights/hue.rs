//! Philips Hue lights in the show, through the Hue Entertainment API.
//!
//! The normal Hue REST API only takes a few commands per second, far too slow
//! for a light show. The Entertainment API streams colours for an
//! *entertainment area* (up to 20 channels) over UDP, encrypted with DTLS-PSK,
//! at 25-50 updates per second. The app pairs with the bridge once (link
//! button), keeps the app key and client key in the OS keychain, starts
//! streaming for the chosen area and sends the colours the show renders for
//! the area's channels, next to any DMX output.

use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::show::Look;

/// The DJ's Hue settings (keys are in the keychain, not here).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HueSettings {
    pub enabled: bool,
    /// IP address of the bridge on the LAN.
    pub bridge: String,
    /// Entertainment area (entertainment configuration id).
    pub area: String,
    /// The area's channels as fixtures in the show.
    pub channels: Vec<HueChannel>,
    /// Lamps the DJ picked (see `hue_lamps`). Lamps that can stream play
    /// through `channels`; the others get slower REST updates.
    pub lamps: Vec<super::hue_lamps::HueLamp>,
    /// Rooms and zones the DJ picked as a whole (ids).
    pub rooms: Vec<String>,
    /// Hue lamps follow the show softly (default) instead of every flash:
    /// they react with a delay and cannot flash fast.
    pub sharp: bool,
}

/// One channel of an entertainment area: a lamp or a segment of a strip.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HueChannel {
    pub id: u8,
    pub name: String,
    /// Position in the room from the area, -1..1 (left/right, back/front).
    pub x: f32,
    pub y: f32,
    /// Fixture group in the show (see `groups`); empty = none.
    pub group: String,
    /// The lamp (light id) this channel belongs to; empty in older settings.
    pub lamp: String,
}

/// An entertainment area as the bridge describes it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HueArea {
    pub id: String,
    pub name: String,
    pub channels: Vec<HueChannel>,
}

/// App key (REST and DTLS identity) and client key (DTLS PSK, hex).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HueKeys {
    pub app_key: String,
    pub client_key: String,
}

#[derive(Debug, thiserror::Error)]
pub enum HueError {
    #[error("press the link button on the Hue Bridge, then pair again")]
    LinkButton,
    #[error("Hue Bridge: {0}")]
    Bridge(String),
    #[error("Hue Bridge not reachable: {0}")]
    Http(String),
    #[error("Hue streaming: {0}")]
    Stream(String),
}

/// REST access to one bridge. `base` is `https://<ip>`; tests use a plain
/// HTTP fake.
pub struct Bridge {
    base: String,
    http: reqwest::blocking::Client,
}

impl Bridge {
    pub fn new(ip: &str) -> Result<Self, HueError> {
        Self::with_base(&format!("https://{}", ip.trim()))
    }

    pub fn with_base(base: &str) -> Result<Self, HueError> {
        let http = reqwest::blocking::Client::builder()
            // The bridge uses a certificate signed by Signify's own CA for
            // its id; it is only reached on the LAN.
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| HueError::Http(e.to_string()))?;
        Ok(Self {
            base: base.trim_end_matches('/').to_string(),
            http,
        })
    }

    /// Pairs with the bridge; the DJ pressed the link button just before.
    pub fn pair(&self) -> Result<HueKeys, HueError> {
        let body = serde_json::json!({"devicetype": "ai_disco#desktop", "generateclientkey": true});
        let answer: serde_json::Value = self
            .http
            .post(format!("{}/api", self.base))
            .json(&body)
            .send()
            .and_then(|r| r.json())
            .map_err(|e| HueError::Http(e.to_string()))?;
        parse_pairing(&answer)
    }

    /// Entertainment areas with their channels.
    pub fn areas(&self, keys: &HueKeys) -> Result<Vec<HueArea>, HueError> {
        let answer: serde_json::Value = self
            .http
            .get(format!(
                "{}/clip/v2/resource/entertainment_configuration",
                self.base
            ))
            .header("hue-application-key", &keys.app_key)
            .send()
            .and_then(|r| r.json())
            .map_err(|e| HueError::Http(e.to_string()))?;
        parse_areas(&answer)
    }

    /// A CLIP v2 request; returns the answer or the bridge's first error.
    pub fn clip(
        &self,
        keys: &HueKeys,
        method: reqwest::Method,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, HueError> {
        let mut req = self
            .http
            .request(method, format!("{}/clip/v2/resource/{path}", self.base))
            .header("hue-application-key", &keys.app_key);
        if let Some(b) = body {
            req = req.json(b);
        }
        let answer: serde_json::Value = req
            .send()
            .and_then(|r| r.json())
            .map_err(|e| HueError::Http(e.to_string()))?;
        match answer["errors"].as_array().and_then(|e| e.first()) {
            Some(e) => Err(HueError::Bridge(
                e["description"].as_str().unwrap_or("error").to_string(),
            )),
            None => Ok(answer),
        }
    }

    /// Starts or stops streaming for an area. When streaming stops, the
    /// bridge takes the lamps back from the show.
    pub fn set_streaming(&self, keys: &HueKeys, area: &str, on: bool) -> Result<(), HueError> {
        let answer: serde_json::Value = self
            .http
            .put(format!(
                "{}/clip/v2/resource/entertainment_configuration/{area}",
                self.base
            ))
            .header("hue-application-key", &keys.app_key)
            .json(&serde_json::json!({"action": if on { "start" } else { "stop" }}))
            .send()
            .and_then(|r| r.json())
            .map_err(|e| HueError::Http(e.to_string()))?;
        match answer["errors"].as_array().and_then(|e| e.first()) {
            Some(e) => Err(HueError::Bridge(
                e["description"].as_str().unwrap_or("error").to_string(),
            )),
            None => Ok(()),
        }
    }
}

/// Reads the bridge's answer to a pairing request.
pub fn parse_pairing(answer: &serde_json::Value) -> Result<HueKeys, HueError> {
    let first = &answer[0];
    if let Some(s) = first.get("success") {
        let key = |k: &str| s[k].as_str().unwrap_or_default().to_string();
        let keys = HueKeys {
            app_key: key("username"),
            client_key: key("clientkey"),
        };
        if keys.app_key.is_empty() || keys.client_key.is_empty() {
            return Err(HueError::Bridge("no keys in the answer".into()));
        }
        return Ok(keys);
    }
    match first["error"]["type"].as_u64() {
        Some(101) => Err(HueError::LinkButton),
        _ => Err(HueError::Bridge(
            first["error"]["description"]
                .as_str()
                .unwrap_or("unexpected answer")
                .to_string(),
        )),
    }
}

/// Reads entertainment areas from a CLIP v2 answer.
pub fn parse_areas(answer: &serde_json::Value) -> Result<Vec<HueArea>, HueError> {
    if let Some(e) = answer["errors"].as_array().and_then(|e| e.first()) {
        return Err(HueError::Bridge(
            e["description"].as_str().unwrap_or("error").to_string(),
        ));
    }
    let data = answer["data"].as_array().cloned().unwrap_or_default();
    Ok(data
        .iter()
        .map(|a| {
            let name = a["metadata"]["name"].as_str().unwrap_or("Hue").to_string();
            let channels = a["channels"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|c| {
                    let id = c["channel_id"].as_u64().unwrap_or(0) as u8;
                    HueChannel {
                        id,
                        name: format!("{name} {}", id + 1),
                        x: c["position"]["x"].as_f64().unwrap_or(0.0) as f32,
                        y: c["position"]["y"].as_f64().unwrap_or(0.0) as f32,
                        ..Default::default()
                    }
                })
                .collect();
            HueArea {
                id: a["id"].as_str().unwrap_or_default().to_string(),
                name,
                channels,
            }
        })
        .collect())
}

/// Channels from left to right, so chases run across the room.
pub fn ordered(channels: &[HueChannel]) -> Vec<HueChannel> {
    let mut c = channels.to_vec();
    c.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.id.cmp(&b.id)));
    c
}

/// Hue channels as fixtures for the show (colour and dimmer, their groups),
/// to render after the DMX patch.
pub fn fixtures(s: &HueSettings) -> Vec<super::PatchedFixture> {
    if !s.enabled {
        return Vec::new();
    }
    use super::Channel::*;
    let fixture = |name: String, group: String| super::PatchedFixture {
        name,
        group,
        profile: super::Profile::new("Philips Hue", &[Dimmer, Red, Green, Blue, White]),
        ..Default::default()
    };
    ordered(&s.channels)
        .into_iter()
        .map(|c| fixture(c.name, c.group))
        .chain(
            super::hue_lamps::slow_lamps(s)
                .into_iter()
                .map(|l| fixture(l.name.clone(), l.group.clone())),
        )
        .collect()
}

/// Name and kind of every Hue lamp in show order (as `fixtures`), for the
/// preview.
pub fn views(s: &HueSettings) -> Vec<HueView> {
    if !s.enabled {
        return Vec::new();
    }
    let kind_of = |lamp: &str| {
        s.lamps
            .iter()
            .find(|l| l.id == lamp)
            .map(|l| l.kind)
            .unwrap_or_default()
    };
    ordered(&s.channels)
        .into_iter()
        .map(|c| HueView {
            kind: kind_of(&c.lamp),
            name: c.name,
            fast: true,
            look: Look::default(),
        })
        .chain(
            super::hue_lamps::slow_lamps(s)
                .into_iter()
                .map(|l| HueView {
                    name: l.name.clone(),
                    kind: l.kind,
                    fast: false,
                    look: Look::default(),
                }),
        )
        .collect()
}

/// A Hue lamp (or strip segment) as the preview draws it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HueView {
    pub name: String,
    pub kind: super::hue_lamps::LampKind,
    /// Streams in time with the music (entertainment); else slow updates.
    pub fast: bool,
    /// What the lamp shows now (white tone or plain white for lamps without
    /// colour).
    pub look: Look,
}

/// Bridges on the LAN from Signify's discovery service (IP addresses).
pub fn discover() -> Result<Vec<String>, HueError> {
    let answer: serde_json::Value = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .and_then(|c| c.get("https://discovery.meethue.com/").send())
        .and_then(|r| r.json())
        .map_err(|e| HueError::Http(e.to_string()))?;
    Ok(answer
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|b| b["internalipaddress"].as_str().map(str::to_string))
        .collect())
}

/// Most channels in one entertainment area.
pub const MAX_CHANNELS: usize = 20;

/// RGB of a look as Hue sees it (dimmer applied, white mixed in, no strobe:
/// Hue lamps cannot flash fast).
pub fn rgb16(l: &Look) -> [u16; 3] {
    let k = l.dimmer.clamp(0.0, 1.0);
    let c = |v: f32| ((v + l.w * 0.8).clamp(0.0, 1.0) * k * 65535.0).round() as u16;
    [c(l.r + l.uv * 0.3), c(l.g), c(l.b + l.uv * 0.6)]
}

/// A HueStream v2 message for an area: header, area id and RGB per channel.
pub fn stream_message(seq: u8, area: &str, colours: &[(u8, [u16; 3])]) -> Vec<u8> {
    let mut p = Vec::with_capacity(52 + 7 * colours.len());
    p.extend_from_slice(b"HueStream");
    p.extend_from_slice(&[0x02, 0x00]); // API version 2.0
    p.push(seq);
    p.extend_from_slice(&[0, 0]); // reserved
    p.push(0x00); // colour space RGB
    p.push(0); // reserved
    let mut id = [b'0'; 36];
    for (d, s) in id.iter_mut().zip(area.bytes()) {
        *d = s;
    }
    p.extend_from_slice(&id);
    for (ch, rgb) in colours.iter().take(MAX_CHANNELS) {
        p.push(*ch);
        for v in rgb {
            p.extend_from_slice(&v.to_be_bytes());
        }
    }
    p
}

/// Streams colours to the bridge on its own thread (DTLS over UDP port
/// 2100). Send the newest frame with [`HueStream::send`]; frames that pile up
/// are skipped. Dropping it ends the stream.
pub struct HueStream {
    tx: mpsc::SyncSender<Vec<(u8, [u16; 3])>>,
    error: Arc<std::sync::Mutex<Option<String>>>,
}

impl HueStream {
    /// Connects to `addr` (bridge IP and port 2100) with the paired keys.
    pub fn start(
        addr: std::net::SocketAddr,
        area: String,
        keys: HueKeys,
    ) -> Result<Self, HueError> {
        let psk = hex::decode(keys.client_key.trim())
            .map_err(|_| HueError::Stream("client key is not hex".into()))?;
        let (tx, rx) = mpsc::sync_channel::<Vec<(u8, [u16; 3])>>(2);
        let error = Arc::new(std::sync::Mutex::new(None));
        let err = error.clone();
        let (ready_tx, ready_rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("hue-stream".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e.to_string()));
                        return;
                    }
                };
                rt.block_on(async move {
                    let conn = match connect(addr, &keys.app_key, psk).await {
                        Ok(c) => {
                            let _ = ready_tx.send(Ok(()));
                            c
                        }
                        Err(e) => {
                            let _ = ready_tx.send(Err(e));
                            return;
                        }
                    };
                    let mut seq: u8 = 0;
                    while let Ok(mut frame) = rx.recv() {
                        // Skip to the newest frame.
                        while let Ok(newer) = rx.try_recv() {
                            frame = newer;
                        }
                        seq = seq.wrapping_add(1);
                        let msg = stream_message(seq, &area, &frame);
                        if let Err(e) = webrtc_util::Conn::send(&conn, &msg).await {
                            *err.lock().unwrap_or_else(|e| e.into_inner()) = Some(e.to_string());
                            break;
                        }
                    }
                    let _ = conn.close().await;
                });
            })
            .map_err(|e| HueError::Stream(e.to_string()))?;
        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => Ok(Self { tx, error }),
            Ok(Err(e)) => Err(HueError::Stream(e)),
            Err(_) => Err(HueError::Stream("no answer from the bridge".into())),
        }
    }

    /// Queues the colours of one frame (channel id, RGB 16 bit).
    pub fn send(&self, colours: Vec<(u8, [u16; 3])>) -> Result<(), HueError> {
        if let Some(e) = self.error.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            return Err(HueError::Stream(e));
        }
        match self.tx.try_send(colours) {
            Ok(()) | Err(mpsc::TrySendError::Full(_)) => Ok(()),
            Err(mpsc::TrySendError::Disconnected(_)) => {
                Err(HueError::Stream("stream ended".into()))
            }
        }
    }
}

/// Both rustls crypto providers are in the build (reqwest and the DTLS
/// crate pick different ones), so the process default is set explicitly.
fn install_crypto() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

async fn connect(
    addr: std::net::SocketAddr,
    identity: &str,
    psk: Vec<u8>,
) -> Result<webrtc_dtls::conn::DTLSConn, String> {
    use webrtc_dtls::cipher_suite::CipherSuiteId;
    install_crypto();
    let socket = tokio::net::UdpSocket::bind("0.0.0.0:0")
        .await
        .map_err(|e| e.to_string())?;
    socket.connect(addr).await.map_err(|e| e.to_string())?;
    let config = webrtc_dtls::config::Config {
        psk: Some(Arc::new(move |_hint: &[u8]| Ok(psk.clone()))),
        psk_identity_hint: Some(identity.as_bytes().to_vec()),
        cipher_suites: vec![CipherSuiteId::Tls_Psk_With_Aes_128_Gcm_Sha256],
        ..Default::default()
    };
    let conn: Arc<dyn webrtc_util::Conn + Send + Sync> = Arc::new(socket);
    tokio::time::timeout(
        Duration::from_secs(8),
        webrtc_dtls::conn::DTLSConn::new(conn, config, true, None),
    )
    .await
    .map_err(|_| "DTLS handshake timed out".to_string())?
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_answers() {
        let ok = serde_json::json!([{"success": {"username": "app", "clientkey": "00FF"}}]);
        assert_eq!(
            parse_pairing(&ok).unwrap(),
            HueKeys {
                app_key: "app".into(),
                client_key: "00FF".into()
            }
        );
        let button =
            serde_json::json!([{"error": {"type": 101, "description": "link button not pressed"}}]);
        assert!(matches!(parse_pairing(&button), Err(HueError::LinkButton)));
    }

    #[test]
    fn areas_and_channels_left_to_right() {
        let answer = serde_json::json!({"errors": [], "data": [{
            "id": "1a8d99cc-967b-44f2-9202-43f976c0fa6b",
            "metadata": {"name": "Party room"},
            "channels": [
                {"channel_id": 0, "position": {"x": 0.8, "y": 0.0, "z": 0.0}},
                {"channel_id": 1, "position": {"x": -0.8, "y": 0.5, "z": 0.0}}
            ]
        }]});
        let areas = parse_areas(&answer).unwrap();
        assert_eq!(areas[0].name, "Party room");
        let ids: Vec<u8> = ordered(&areas[0].channels).iter().map(|c| c.id).collect();
        assert_eq!(ids, vec![1, 0]);
        let err = serde_json::json!({"errors": [{"description": "unauthorized user"}]});
        assert!(parse_areas(&err).is_err());
    }

    #[test]
    fn stream_message_layout() {
        let area = "1a8d99cc-967b-44f2-9202-43f976c0fa6b";
        let m = stream_message(7, area, &[(3, [0xffff, 0x0102, 0])]);
        assert_eq!(&m[0..9], b"HueStream");
        assert_eq!(&m[9..11], &[2, 0]);
        assert_eq!(m[11], 7);
        assert_eq!(m[14], 0); // RGB
        assert_eq!(&m[16..52], area.as_bytes());
        assert_eq!(&m[52..], &[3, 0xff, 0xff, 0x01, 0x02, 0, 0]);
        // At most 20 channels.
        let many: Vec<_> = (0..30).map(|i| (i as u8, [0u16; 3])).collect();
        assert_eq!(stream_message(0, area, &many).len(), 52 + 7 * 20);
    }

    #[test]
    fn colours_take_the_dimmer_and_no_strobe() {
        let l = Look {
            dimmer: 0.5,
            r: 1.0,
            strobe: 1.0,
            ..Default::default()
        };
        assert_eq!(rgb16(&l), [32768, 0, 0]);
    }

    #[test]
    fn streams_over_dtls_psk() {
        use webrtc_util::conn::Listener;
        let (addr_tx, addr_rx) = mpsc::channel();
        let (msg_tx, msg_rx) = mpsc::channel();
        // A fake bridge: DTLS server with the client key as PSK.
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            install_crypto();
            rt.block_on(async move {
                let config = webrtc_dtls::config::Config {
                    psk: Some(Arc::new(|hint: &[u8]| {
                        assert_eq!(hint, b"app");
                        Ok(vec![0x00, 0x11, 0x22, 0x33])
                    })),
                    psk_identity_hint: Some(b"bridge".to_vec()),
                    cipher_suites: vec![
                        webrtc_dtls::cipher_suite::CipherSuiteId::Tls_Psk_With_Aes_128_Gcm_Sha256,
                    ],
                    ..Default::default()
                };
                let l = webrtc_dtls::listener::listen("127.0.0.1:0", config)
                    .await
                    .unwrap();
                addr_tx.send(l.addr().await.unwrap()).unwrap();
                let (conn, _) = l.accept().await.unwrap();
                let mut buf = vec![0u8; 512];
                let n = conn.recv(&mut buf).await.unwrap();
                msg_tx.send(buf[..n].to_vec()).unwrap();
            });
        });
        let addr = addr_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let keys = HueKeys {
            app_key: "app".into(),
            client_key: "00112233".into(),
        };
        let stream = HueStream::start(addr, "area".into(), keys).unwrap();
        stream.send(vec![(0, [1, 2, 3])]).unwrap();
        let msg = msg_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(&msg[0..9], b"HueStream");
        assert_eq!(&msg[52..], &[0, 0, 1, 0, 2, 0, 3]);
    }

    #[test]
    fn talks_to_a_fake_bridge() {
        use std::io::{Read, Write};
        // Answers pairing, areas and start with canned JSON over plain HTTP.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(3) {
                let mut s = stream.unwrap();
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let body = if req.starts_with("POST /api") {
                    r#"[{"success":{"username":"app","clientkey":"0011"}}]"#.to_string()
                } else if req.starts_with("GET") {
                    assert!(req.to_lowercase().contains("hue-application-key: app"));
                    r#"{"errors":[],"data":[{"id":"area","metadata":{"name":"Living"},"channels":[{"channel_id":0,"position":{"x":0,"y":0,"z":0}}]}]}"#.to_string()
                } else {
                    assert!(req.contains(r#""action":"start""#), "{req}");
                    r#"{"errors":[],"data":[]}"#.to_string()
                };
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
            }
        });
        let b = Bridge::with_base(&format!("http://127.0.0.1:{port}")).unwrap();
        let keys = b.pair().unwrap();
        assert_eq!(keys.app_key, "app");
        let areas = b.areas(&keys).unwrap();
        assert_eq!(areas[0].channels.len(), 1);
        b.set_streaming(&keys, "area", true).unwrap();
    }
}
