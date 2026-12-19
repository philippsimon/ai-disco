//! Picking Philips Hue lamps for the show, and the lamps that cannot stream.
//!
//! The bridge lists its lamps, rooms and zones. The DJ picks lamps (or whole
//! rooms and zones); the app then builds its own entertainment area
//! ("AI Disco") from the picked lamps that can stream, so the DJ needs no
//! area made in the Hue app. Lamps that cannot stream (white or white
//! ambiance lamps, older colour lamps, more than ten lamps) still play: they
//! get REST updates about once a second with soft transitions, with the
//! colour, the white tone or only the brightness they support.

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::hue::{Bridge, HueChannel, HueError, HueKeys, HueSettings};
use super::show::Look;

/// What a lamp can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LampKind {
    /// Colours, white tones and brightness.
    #[default]
    Color,
    /// White tones (warm to cool) and brightness.
    Ambiance,
    /// Brightness only.
    White,
}

/// A Hue lamp as the bridge lists it; in the settings with its show group.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HueLamp {
    /// Light service id.
    pub id: String,
    pub name: String,
    pub kind: LampKind,
    /// Colour temperature range in mirek: [coolest, warmest].
    pub mirek: [u16; 2],
    /// Entertainment service id when the lamp can stream; empty if not.
    pub entertainment: String,
    /// Room the lamp is in (name), for the list.
    pub room: String,
    /// Fixture group in the show; empty = none.
    pub group: String,
    /// Most brightness the lamp may have, 0..1; none = full.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_level: Option<f32>,
}

impl HueLamp {
    /// Brightness limit 0..1.
    pub fn level_cap(&self) -> f32 {
        self.max_level.unwrap_or(1.0).clamp(0.0, 1.0)
    }
}

/// Brightness limits of the Hue lamps in show order (as `hue::fixtures`).
pub fn caps(s: &HueSettings) -> Vec<f32> {
    let cap = |lamp: &str| {
        s.lamps
            .iter()
            .find(|l| l.id == lamp)
            .map_or(1.0, HueLamp::level_cap)
    };
    super::hue::ordered(&s.channels)
        .iter()
        .map(|c| cap(&c.lamp))
        .chain(slow_lamps(s).into_iter().map(HueLamp::level_cap))
        .collect()
}

/// A room or zone of the bridge with its lamps (light ids).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HueRoom {
    pub id: String,
    pub name: String,
    pub zone: bool,
    pub lamps: Vec<String>,
}

/// Everything the bridge has to pick from.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HueInventory {
    pub lamps: Vec<HueLamp>,
    pub rooms: Vec<HueRoom>,
}

/// Name of the entertainment area the app makes on the bridge.
pub const AREA_NAME: &str = "AI Disco";
/// Most lamps in one entertainment area (the bridge refuses more).
pub const MAX_AREA_LAMPS: usize = 10;

fn data(v: &Value) -> Vec<Value> {
    v["data"].as_array().cloned().unwrap_or_default()
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// Reads lamps, rooms and zones from the CLIP v2 answers for `light`,
/// `entertainment`, `room` and `zone`.
pub fn parse_inventory(lights: &Value, ents: &Value, rooms: &Value, zones: &Value) -> HueInventory {
    // Device -> entertainment service that can render (stream) colours.
    let streams: Vec<(String, String)> = data(ents)
        .iter()
        .filter(|e| e["renderer"].as_bool().unwrap_or(false))
        .map(|e| (s(&e["owner"]["rid"]), s(&e["id"])))
        .collect();
    let mut lamps: Vec<(String, HueLamp)> = data(lights)
        .iter()
        .map(|l| {
            let device = s(&l["owner"]["rid"]);
            let schema = &l["color_temperature"]["mirek_schema"];
            let kind = if l.get("color").is_some() {
                LampKind::Color
            } else if l.get("color_temperature").is_some() {
                LampKind::Ambiance
            } else {
                LampKind::White
            };
            let lamp = HueLamp {
                id: s(&l["id"]),
                name: l["metadata"]["name"].as_str().unwrap_or("Hue").to_string(),
                kind,
                mirek: [
                    schema["mirek_minimum"].as_u64().unwrap_or(153) as u16,
                    schema["mirek_maximum"].as_u64().unwrap_or(454) as u16,
                ],
                entertainment: streams
                    .iter()
                    .find(|(d, _)| *d == device)
                    .map(|(_, e)| e.clone())
                    .unwrap_or_default(),
                ..Default::default()
            };
            (device, lamp)
        })
        .collect();
    // Children are devices (rooms) or lights/devices (zones).
    let members = |g: &Value, lamps: &[(String, HueLamp)]| -> Vec<String> {
        let mut ids = Vec::new();
        for c in g["children"].as_array().cloned().unwrap_or_default() {
            let rid = s(&c["rid"]);
            for (device, l) in lamps {
                if (*device == rid || l.id == rid) && !ids.contains(&l.id) {
                    ids.push(l.id.clone());
                }
            }
        }
        ids
    };
    let mut out_rooms = Vec::new();
    for (answer, zone) in [(rooms, false), (zones, true)] {
        for g in data(answer) {
            let ids = members(&g, &lamps);
            let name = g["metadata"]["name"].as_str().unwrap_or("Hue").to_string();
            if !zone {
                for (_, l) in lamps.iter_mut().filter(|(_, l)| ids.contains(&l.id)) {
                    l.room = name.clone();
                }
            }
            out_rooms.push(HueRoom {
                id: s(&g["id"]),
                name,
                zone,
                lamps: ids,
            });
        }
    }
    let mut lamps: Vec<HueLamp> = lamps.into_iter().map(|(_, l)| l).collect();
    lamps.sort_by(|a, b| a.room.cmp(&b.room).then(a.name.cmp(&b.name)));
    HueInventory {
        lamps,
        rooms: out_rooms,
    }
}

/// Picked lamps that play through REST: those not in a streaming channel.
pub fn slow_lamps(s: &HueSettings) -> Vec<&HueLamp> {
    s.lamps
        .iter()
        .filter(|l| !s.channels.iter().any(|c| c.lamp == l.id))
        .collect()
}

/// The lamps that go into the app's entertainment area: those that can
/// stream, at most ten, in the DJ's order.
pub fn area_lamps(lamps: &[HueLamp]) -> Vec<&HueLamp> {
    lamps
        .iter()
        .filter(|l| !l.entertainment.is_empty())
        .take(MAX_AREA_LAMPS)
        .collect()
}

/// Locations for an entertainment area: the lamps side by side from left to
/// right, so chases run across the room.
pub fn area_locations(lamps: &[&HueLamp]) -> Value {
    let n = lamps.len();
    let locations: Vec<Value> = lamps
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let x = if n > 1 {
                -1.0 + 2.0 * i as f64 / (n - 1) as f64
            } else {
                0.0
            };
            json!({
                "service": {"rid": l.entertainment, "rtype": "entertainment"},
                "positions": [{"x": x, "y": 0.0, "z": 0.0}]
            })
        })
        .collect();
    json!({ "service_locations": locations })
}

/// Channels of an entertainment configuration, named after their lamps
/// (strips with several channels get numbered segments).
pub fn parse_channels(config: &Value, lamps: &[HueLamp]) -> Vec<HueChannel> {
    let channels = config["channels"].as_array().cloned().unwrap_or_default();
    let lamp_of = |c: &Value| {
        let rid = s(&c["members"][0]["service"]["rid"]);
        lamps
            .iter()
            .find(|l| l.entertainment == rid && !rid.is_empty())
    };
    let segments = |lamp: &HueLamp| {
        channels
            .iter()
            .filter(|c| lamp_of(c).is_some_and(|l| l.id == lamp.id))
            .count()
    };
    let mut seen: Vec<(String, usize)> = Vec::new();
    channels
        .iter()
        .map(|c| {
            let id = c["channel_id"].as_u64().unwrap_or(0) as u8;
            let x = c["position"]["x"].as_f64().unwrap_or(0.0) as f32;
            let y = c["position"]["y"].as_f64().unwrap_or(0.0) as f32;
            match lamp_of(c) {
                Some(l) => {
                    let name = if segments(l) > 1 {
                        let n = match seen.iter_mut().find(|(id, _)| *id == l.id) {
                            Some((_, n)) => {
                                *n += 1;
                                *n
                            }
                            None => {
                                seen.push((l.id.clone(), 1));
                                1
                            }
                        };
                        format!("{} {n}", l.name)
                    } else {
                        l.name.clone()
                    };
                    HueChannel {
                        id,
                        name,
                        x,
                        y,
                        group: l.group.clone(),
                        lamp: l.id.clone(),
                    }
                }
                None => HueChannel {
                    id,
                    name: format!("Hue {}", id + 1),
                    x,
                    y,
                    ..Default::default()
                },
            }
        })
        .collect()
}

impl Bridge {
    /// Lamps, rooms and zones of the bridge.
    pub fn inventory(&self, keys: &HueKeys) -> Result<HueInventory, HueError> {
        let get = |p: &str| self.clip(keys, Method::GET, p, None);
        Ok(parse_inventory(
            &get("light")?,
            &get("entertainment")?,
            &get("room")?,
            &get("zone")?,
        ))
    }

    /// Makes or updates the app's entertainment area for the picked lamps
    /// and returns its id and channels. `current` is the area the settings
    /// use now; it is reused when the app made it.
    pub fn apply_lamps(
        &self,
        keys: &HueKeys,
        current: &str,
        lamps: &[HueLamp],
    ) -> Result<(String, Vec<HueChannel>), HueError> {
        let fast = area_lamps(lamps);
        let configs = data(&self.clip(keys, Method::GET, "entertainment_configuration", None)?);
        let ours = |c: &&Value| c["metadata"]["name"].as_str() == Some(AREA_NAME);
        let existing = configs
            .iter()
            .filter(ours)
            .find(|c| s(&c["id"]) == current)
            .or_else(|| configs.iter().find(ours))
            .map(|c| s(&c["id"]));
        if fast.is_empty() {
            return Ok((existing.unwrap_or_default(), Vec::new()));
        }
        let locations = area_locations(&fast);
        let id = match existing {
            Some(id) => {
                // The bridge refuses changes while the area streams.
                let path = format!("entertainment_configuration/{id}");
                let _ = self.clip(keys, Method::PUT, &path, Some(&json!({"action": "stop"})));
                self.clip(
                    keys,
                    Method::PUT,
                    &path,
                    Some(&json!({ "locations": locations })),
                )?;
                id
            }
            None => {
                let body = json!({
                    "type": "entertainment_configuration",
                    "metadata": {"name": AREA_NAME},
                    "configuration_type": "music",
                    "locations": locations,
                });
                let answer = self.clip(
                    keys,
                    Method::POST,
                    "entertainment_configuration",
                    Some(&body),
                )?;
                let id = s(&answer["data"][0]["rid"]);
                if id.is_empty() {
                    return Err(HueError::Bridge("no area in the answer".into()));
                }
                id
            }
        };
        let config = self.clip(
            keys,
            Method::GET,
            &format!("entertainment_configuration/{id}"),
            None,
        )?;
        Ok((
            id,
            parse_channels(&data(&config).first().cloned().unwrap_or_default(), lamps),
        ))
    }
}

/// CIE xy of an RGB colour (0..1) for Hue's wide gamut.
pub fn xy(rgb: [f32; 3]) -> [f32; 2] {
    let g = |v: f32| {
        if v > 0.04045 {
            ((v + 0.055) / 1.055).powf(2.4)
        } else {
            v / 12.92
        }
    };
    let [r, gr, b] = rgb.map(g);
    let x = r * 0.664_511 + gr * 0.154_324 + b * 0.162_028;
    let y = r * 0.283_881 + gr * 0.668_433 + b * 0.047_685;
    let z = r * 0.000_088 + gr * 0.072_310 + b * 0.986_039;
    let sum = x + y + z;
    if sum <= 0.0 {
        return [0.3127, 0.3290]; // D65 white
    }
    [x / sum, y / sum]
}

/// The colour a look gives a Hue lamp (white mixed in, no strobe) and its
/// brightness 0..1.
fn colour(l: &Look) -> ([f32; 3], f32) {
    let c = |v: f32| (v + l.w * 0.8).clamp(0.0, 1.0);
    let rgb = [c(l.r + l.uv * 0.3), c(l.g), c(l.b + l.uv * 0.6)];
    let peak = rgb.iter().copied().fold(0.0, f32::max);
    let level = (peak * l.dimmer).clamp(0.0, 1.0);
    if peak <= 0.0 {
        return ([0.0; 3], 0.0);
    }
    (rgb.map(|v| v / peak), level)
}

/// White tone for a look in mirek: reds and oranges warm, blues cool.
pub fn mirek(l: &Look, range: [u16; 2]) -> u16 {
    let (rgb, _) = colour(l);
    let warm = if rgb[0] + rgb[2] > 0.0 {
        rgb[0] / (rgb[0] + rgb[2])
    } else {
        0.5
    };
    let [cool, warmest] = range;
    (cool as f32 + warm * (warmest.saturating_sub(cool)) as f32).round() as u16
}

/// What one lamp shows for a look, as the preview draws it: the colour for
/// colour lamps, a white tone or plain white for the others; brightness in
/// the dimmer.
pub fn as_lamp_sees(l: &Look, kind: LampKind) -> Look {
    let (rgb, level) = colour(l);
    let [r, g, b] = match kind {
        LampKind::Color => rgb,
        LampKind::Ambiance => {
            let m = mirek(l, [153, 454]) as f32;
            let warm = (m - 153.0) / 301.0;
            [1.0, 1.0 - 0.3 * warm, 1.0 - 0.7 * warm]
        }
        LampKind::White => [1.0, 0.95, 0.85],
    };
    Look {
        dimmer: level,
        r,
        g,
        b,
        ..Default::default()
    }
}

/// The REST body that sets a lamp to a look, fading for `ms`.
pub fn light_body(lamp: &HueLamp, l: &Look, ms: u32) -> Value {
    let (rgb, level) = colour(l);
    if level < 0.01 {
        return json!({"on": {"on": false}, "dynamics": {"duration": ms}});
    }
    let mut body = json!({
        "on": {"on": true},
        "dimming": {"brightness": (level * 100.0).clamp(1.0, 100.0)},
        "dynamics": {"duration": ms},
    });
    match lamp.kind {
        LampKind::Color => {
            let [x, y] = xy(rgb);
            body["color"] = json!({"xy": {"x": x, "y": y}});
        }
        LampKind::Ambiance => {
            body["color_temperature"] = json!({"mirek": mirek(l, lamp.mirek)});
        }
        LampKind::White => {}
    }
    body
}

/// Time between two REST commands: the bridge takes about ten a second.
pub const REST_GAP: Duration = Duration::from_millis(110);

/// Sends the newest looks to the slow lamps on its own thread, one lamp per
/// command in turn, skipping lamps whose look did not change.
pub struct SlowLamps {
    tx: mpsc::SyncSender<Vec<(HueLamp, Look)>>,
    error: Arc<Mutex<Option<String>>>,
}

impl SlowLamps {
    pub fn start(bridge: Bridge, keys: HueKeys) -> Result<Self, HueError> {
        let (tx, rx) = mpsc::sync_channel::<Vec<(HueLamp, Look)>>(2);
        let error = Arc::new(Mutex::new(None));
        let err = error.clone();
        std::thread::Builder::new()
            .name("hue-rest".into())
            .spawn(move || {
                let mut frame: Vec<(HueLamp, Look)> = Vec::new();
                let mut sent: Vec<(String, Value, Instant)> = Vec::new();
                let mut next = 0usize;
                loop {
                    // Take the newest frame; end when the show drops us.
                    loop {
                        match rx.try_recv() {
                            Ok(f) => frame = f,
                            Err(mpsc::TryRecvError::Empty) => break,
                            Err(mpsc::TryRecvError::Disconnected) => return,
                        }
                    }
                    if frame.is_empty() {
                        match rx.recv_timeout(Duration::from_millis(500)) {
                            Ok(f) => frame = f,
                            Err(mpsc::RecvTimeoutError::Timeout) => continue,
                            Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        }
                    }
                    let n = frame.len().max(1);
                    let fade = (REST_GAP.as_millis() as u32 * n as u32).max(800);
                    // Find the next lamp that needs a command.
                    let mut sent_one = false;
                    for _ in 0..frame.len() {
                        let (lamp, look) = &frame[next % frame.len()];
                        next = (next + 1) % frame.len();
                        let body = light_body(lamp, look, fade);
                        let same = sent.iter().any(|(id, b, at)| {
                            *id == lamp.id
                                && close(b, &body)
                                && at.elapsed() < Duration::from_secs(10)
                        });
                        if same {
                            continue;
                        }
                        let path = format!("light/{}", lamp.id);
                        let result = bridge.clip(&keys, Method::PUT, &path, Some(&body));
                        *err.lock().unwrap_or_else(|e| e.into_inner()) =
                            result.err().map(|e| e.to_string());
                        sent.retain(|(id, _, _)| *id != lamp.id);
                        sent.push((lamp.id.clone(), body, Instant::now()));
                        sent_one = true;
                        break;
                    }
                    std::thread::sleep(if sent_one { REST_GAP } else { REST_GAP * 2 });
                }
            })
            .map_err(|e| HueError::Stream(e.to_string()))?;
        Ok(Self { tx, error })
    }

    /// Queues the looks of the slow lamps; old frames are skipped.
    pub fn send(&self, frame: Vec<(HueLamp, Look)>) -> Option<String> {
        let _ = self.tx.try_send(frame);
        self.error.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// Whether two REST bodies set nearly the same light (no visible change).
fn close(a: &Value, b: &Value) -> bool {
    let num = |v: &Value, p: &str| v.pointer(p).and_then(Value::as_f64).unwrap_or(-1.0);
    a["on"] == b["on"]
        && (num(a, "/dimming/brightness") - num(b, "/dimming/brightness")).abs() < 3.0
        && (num(a, "/color/xy/x") - num(b, "/color/xy/x")).abs() < 0.01
        && (num(a, "/color/xy/y") - num(b, "/color/xy/y")).abs() < 0.01
        && (num(a, "/color_temperature/mirek") - num(b, "/color_temperature/mirek")).abs() < 8.0
}

/// Eases looks toward the show's looks: Hue lamps react with a delay, so
/// following every flash makes them blink; `tau` is the time constant.
pub fn smooth(prev: &mut Vec<Look>, target: &[Look], dt: f32, tau: f32) {
    if prev.len() != target.len() {
        *prev = target.to_vec();
        return;
    }
    let k = if tau > 0.0 {
        1.0 - (-dt / tau).exp()
    } else {
        1.0
    };
    for (p, t) in prev.iter_mut().zip(target) {
        let ease = |a: f32, b: f32| a + (b - a) * k;
        *p = Look {
            dimmer: ease(p.dimmer, t.dimmer),
            r: ease(p.r, t.r),
            g: ease(p.g, t.g),
            b: ease(p.b, t.b),
            w: ease(p.w, t.w),
            uv: ease(p.uv, t.uv),
            ..*t
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inventory() -> HueInventory {
        let lights = json!({"data": [
            {"id": "l1", "owner": {"rid": "d1"}, "metadata": {"name": "Sofa"}, "color": {}, "color_temperature": {"mirek_schema": {"mirek_minimum": 153, "mirek_maximum": 500}}},
            {"id": "l2", "owner": {"rid": "d2"}, "metadata": {"name": "Spot"}, "color_temperature": {"mirek_schema": {"mirek_minimum": 153, "mirek_maximum": 454}}},
            {"id": "l3", "owner": {"rid": "d3"}, "metadata": {"name": "Hall"}},
            {"id": "l4", "owner": {"rid": "d4"}, "metadata": {"name": "Strip"}, "color": {}}
        ]});
        let ents = json!({"data": [
            {"id": "e1", "owner": {"rid": "d1"}, "renderer": true},
            {"id": "e4", "owner": {"rid": "d4"}, "renderer": true},
            {"id": "e2", "owner": {"rid": "d2"}, "renderer": false}
        ]});
        let rooms = json!({"data": [
            {"id": "r1", "metadata": {"name": "Living"}, "children": [{"rid": "d1", "rtype": "device"}, {"rid": "d2", "rtype": "device"}, {"rid": "d4", "rtype": "device"}]},
            {"id": "r2", "metadata": {"name": "Hall"}, "children": [{"rid": "d3", "rtype": "device"}]}
        ]});
        let zones = json!({"data": [
            {"id": "z1", "metadata": {"name": "Party"}, "children": [{"rid": "l1", "rtype": "light"}, {"rid": "l3", "rtype": "light"}]}
        ]});
        parse_inventory(&lights, &ents, &rooms, &zones)
    }

    #[test]
    fn lists_lamps_with_their_kind_room_and_stream() {
        let inv = inventory();
        let by = |id: &str| inv.lamps.iter().find(|l| l.id == id).unwrap().clone();
        assert_eq!(by("l1").kind, LampKind::Color);
        assert_eq!(by("l1").entertainment, "e1");
        assert_eq!(by("l1").mirek, [153, 500]);
        assert_eq!(by("l2").kind, LampKind::Ambiance);
        assert_eq!(by("l2").entertainment, "", "not a renderer");
        assert_eq!(by("l3").kind, LampKind::White);
        assert_eq!(by("l3").room, "Hall");
        assert_eq!(by("l4").room, "Living");
        let party = inv.rooms.iter().find(|r| r.id == "z1").unwrap();
        assert!(party.zone);
        assert_eq!(party.lamps, vec!["l1", "l3"]);
        let living = inv.rooms.iter().find(|r| r.id == "r1").unwrap();
        assert_eq!(living.lamps.len(), 3);
    }

    #[test]
    fn area_takes_streaming_lamps_left_to_right_and_the_rest_play_slowly() {
        let inv = inventory();
        let fast = area_lamps(&inv.lamps);
        assert_eq!(
            fast.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(),
            vec!["l1", "l4"]
        );
        let loc = area_locations(&fast);
        assert_eq!(loc["service_locations"][0]["service"]["rid"], "e1");
        assert_eq!(loc["service_locations"][0]["positions"][0]["x"], -1.0);
        assert_eq!(loc["service_locations"][1]["positions"][0]["x"], 1.0);
        // A strip with two segments and a lamp.
        let config = json!({"channels": [
            {"channel_id": 0, "position": {"x": -1.0, "y": 0.0}, "members": [{"service": {"rid": "e4"}, "index": 0}]},
            {"channel_id": 1, "position": {"x": -0.9, "y": 0.0}, "members": [{"service": {"rid": "e4"}, "index": 1}]},
            {"channel_id": 2, "position": {"x": 1.0, "y": 0.0}, "members": [{"service": {"rid": "e1"}, "index": 0}]}
        ]});
        let channels = parse_channels(&config, &inv.lamps);
        let names: Vec<_> = channels.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["Strip 1", "Strip 2", "Sofa"]);
        assert_eq!(channels[2].lamp, "l1");
        let settings = HueSettings {
            enabled: true,
            channels,
            lamps: inv.lamps.clone(),
            ..Default::default()
        };
        let slow: Vec<_> = slow_lamps(&settings).iter().map(|l| l.id.clone()).collect();
        assert_eq!(slow, vec!["l3", "l2"]);
        let views = super::super::hue::views(&settings);
        assert_eq!(views.len(), 5);
        assert!(views[0].fast && !views[4].fast);
        assert_eq!(views[4].kind, LampKind::Ambiance);
        assert_eq!(super::super::hue::fixtures(&settings).len(), 5);
    }

    #[test]
    fn lamps_get_what_they_can_show() {
        let inv = inventory();
        let by = |id: &str| inv.lamps.iter().find(|l| l.id == id).unwrap().clone();
        let red = Look {
            dimmer: 0.5,
            r: 1.0,
            ..Default::default()
        };
        let body = light_body(&by("l1"), &red, 1000);
        assert_eq!(body["dimming"]["brightness"], 50.0);
        assert!(body["color"]["xy"]["x"].as_f64().unwrap() > 0.6);
        // White ambiance: red is warm, blue is cool.
        let warm = light_body(&by("l2"), &red, 1000);
        assert_eq!(warm["color_temperature"]["mirek"], 454);
        assert!(warm.get("color").is_none());
        let blue = Look {
            dimmer: 1.0,
            b: 1.0,
            ..Default::default()
        };
        assert_eq!(
            light_body(&by("l2"), &blue, 1000)["color_temperature"]["mirek"],
            153
        );
        // White lamps: brightness only.
        let white = light_body(&by("l3"), &red, 1000);
        assert!(white.get("color").is_none() && white.get("color_temperature").is_none());
        assert_eq!(white["dimming"]["brightness"], 50.0);
        // Dark looks switch the lamp off.
        let off = light_body(&by("l3"), &Look::default(), 1000);
        assert_eq!(off["on"]["on"], false);
        // The preview shows a white tone for ambiance lamps.
        let seen = as_lamp_sees(&red, LampKind::Ambiance);
        assert!(seen.r > seen.b && seen.dimmer == 0.5);
    }

    #[test]
    fn smoothing_eases_instead_of_blinking() {
        let mut prev = Vec::new();
        let on = Look {
            dimmer: 1.0,
            r: 1.0,
            ..Default::default()
        };
        smooth(&mut prev, &[on], 0.025, 0.4);
        assert_eq!(prev[0].dimmer, 1.0, "starts at the target");
        // A one-frame blackout barely dims the lamp.
        smooth(&mut prev, &[Look::default()], 0.025, 0.4);
        assert!(prev[0].dimmer > 0.9);
        // A long change gets there.
        for _ in 0..200 {
            smooth(&mut prev, &[Look::default()], 0.025, 0.4);
        }
        assert!(prev[0].dimmer < 0.01);
    }

    #[test]
    fn xy_of_white_and_red() {
        let [x, y] = xy([1.0, 1.0, 1.0]);
        assert!((x - 0.3227).abs() < 0.01 && (y - 0.329).abs() < 0.01);
        assert!(xy([1.0, 0.0, 0.0])[0] > 0.65);
        assert_eq!(xy([0.0; 3]), [0.3127, 0.3290]);
    }

    #[test]
    fn makes_the_app_area_on_a_fake_bridge() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (req_tx, req_rx) = mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(3) {
                let mut s = stream.unwrap();
                let mut buf = [0u8; 8192];
                let n = s.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let body = if req
                    .starts_with("GET /clip/v2/resource/entertainment_configuration/new")
                {
                    r#"{"errors":[],"data":[{"id":"new","channels":[{"channel_id":0,"position":{"x":0,"y":0},"members":[{"service":{"rid":"e1"},"index":0}]}]}]}"#
                } else if req.starts_with("GET") {
                    r#"{"errors":[],"data":[{"id":"other","metadata":{"name":"TV"}}]}"#
                } else {
                    r#"{"errors":[],"data":[{"rid":"new","rtype":"entertainment_configuration"}]}"#
                };
                req_tx.send(req).unwrap();
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
            }
        });
        let b = Bridge::with_base(&format!("http://127.0.0.1:{port}")).unwrap();
        let keys = HueKeys {
            app_key: "app".into(),
            client_key: "00".into(),
        };
        let inv = inventory();
        let (id, channels) = b.apply_lamps(&keys, "", &inv.lamps).unwrap();
        assert_eq!(id, "new");
        assert_eq!(channels[0].name, "Sofa");
        let reqs: Vec<String> = req_rx.try_iter().collect();
        assert!(reqs[1].starts_with("POST"), "{}", reqs[1]);
        assert!(reqs[1].contains(r#""name":"AI Disco""#));
    }
}
