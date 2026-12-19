//! Imports fixture types from Open Fixture Library JSON files
//! (<https://open-fixture-library.org>, fixture data under MIT licence).
//! Each mode of the fixture becomes one profile.

use super::rdm::RdmModel;
use serde_json::{Map, Value};

use super::fixture::{Channel, ChannelSpec, Profile, ValueRange};

fn str_of<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// A DMX value from a number or a percentage string ("50%").
fn dmx_value(v: &Value) -> Option<u8> {
    if let Some(n) = v.as_f64() {
        return Some(n.clamp(0.0, 255.0).round() as u8);
    }
    let s = v.as_str()?.trim();
    let pct: f64 = s.strip_suffix('%')?.trim().parse().ok()?;
    Some((pct / 100.0 * 255.0).clamp(0.0, 255.0).round() as u8)
}

fn capabilities(ch: &Value) -> Vec<&Value> {
    if let Some(list) = ch.get("capabilities").and_then(Value::as_array) {
        return list.iter().collect();
    }
    ch.get("capability").into_iter().collect()
}

fn single_function(cap: &Value) -> Option<Channel> {
    Some(match str_of(cap, "type")? {
        "Intensity" => Channel::Dimmer,
        "ColorIntensity" => match str_of(cap, "color")? {
            "Red" => Channel::Red,
            "Green" => Channel::Green,
            "Blue" => Channel::Blue,
            "White" | "Warm White" | "Cold White" => Channel::White,
            "Amber" => Channel::Amber,
            "UV" => Channel::Uv,
            _ => return None,
        },
        "Pan" => Channel::Pan,
        "Tilt" => Channel::Tilt,
        "Zoom" => Channel::Zoom,
        "Speed" | "EffectSpeed" | "PanTiltSpeed" => Channel::Speed,
        "Rotation" | "WheelRotation" | "WheelSlotRotation" | "PrismRotation" => Channel::Rotation,
        "Effect" | "WheelSlot" => Channel::Pattern,
        _ => return None,
    })
}

/// A readable name for one capability.
fn capability_name(cap: &Value, wheels: Option<&Map<String, Value>>, channel: &str) -> String {
    for key in ["effectName", "effectPreset", "comment"] {
        if let Some(s) = str_of(cap, key) {
            return s.to_string();
        }
    }
    let kind = str_of(cap, "type").unwrap_or("Generic");
    if kind == "WheelSlot" {
        let wheel = str_of(cap, "wheel").unwrap_or(channel);
        let slot = cap.get("slotNumber").and_then(Value::as_f64).unwrap_or(0.0);
        let name = wheels
            .and_then(|w| w.get(wheel))
            .and_then(|w| w.get("slots"))
            .and_then(Value::as_array)
            .and_then(|s| s.get((slot.floor() as usize).saturating_sub(1)))
            .and_then(|s| str_of(s, "name").or_else(|| str_of(s, "type")));
        if let Some(n) = name {
            return n.to_string();
        }
        return format!("{wheel} slot {slot}");
    }
    for key in [
        "shutterEffect",
        "color",
        "speedStart",
        "speed",
        "angleStart",
    ] {
        if let Some(s) = cap.get(key).and_then(|v| v.as_str().map(String::from)) {
            return format!("{kind} {s}");
        }
    }
    kind.to_string()
}

fn channel_spec(
    name: &str,
    ch: Option<&Value>,
    wheels: Option<&Map<String, Value>>,
) -> ChannelSpec {
    let mut spec = ChannelSpec::from(Channel::Other);
    spec.description = name.to_string();
    let Some(ch) = ch else {
        return spec;
    };
    if let Some(d) = ch.get("defaultValue").and_then(dmx_value) {
        spec.default = d;
    }
    let caps = capabilities(ch);
    if caps.len() == 1 {
        if let Some(f) = single_function(caps[0]) {
            spec.function = f;
            if f != Channel::Pattern {
                return spec;
            }
        }
        if let Some(c) = str_of(caps[0], "comment") {
            spec.description = format!("{name}: {c}");
        }
    }
    let is_colour_wheel = name.to_lowercase().contains("colo");
    let mut pattern = false;
    for cap in &caps {
        let Some(range) = cap.get("dmxRange").and_then(Value::as_array) else {
            continue;
        };
        let bound = |i: usize| range.get(i).and_then(dmx_value).unwrap_or(0);
        let kind = str_of(cap, "type").unwrap_or("");
        pattern |= kind == "Effect" || (kind == "WheelSlot" && !is_colour_wheel);
        if kind == "ShutterStrobe" && str_of(cap, "shutterEffect") == Some("Open") {
            spec.default = bound(0);
        }
        spec.ranges.push(ValueRange {
            from: bound(0),
            to: bound(1),
            name: capability_name(cap, wheels, name),
            description: str_of(cap, "helpWanted")
                .map(String::from)
                .unwrap_or_default(),
        });
    }
    if caps.len() > 1 {
        spec.function = if pattern {
            Channel::Pattern
        } else {
            Channel::Other
        };
    }
    spec
}

/// Pixel grid (columns, pixels) of an OFL `matrix` with `pixelCount`.
fn matrix_size(v: &Value) -> Option<(u16, u16)> {
    let count = v.get("matrix")?.get("pixelCount")?.as_array()?;
    let n = |i: usize| count.get(i).and_then(Value::as_u64).unwrap_or(1).max(1) as u16;
    Some((n(0), n(0).saturating_mul(n(1)).saturating_mul(n(2))))
}

/// Channels of an OFL `matrixChannels` insert: the template channels once
/// per pixel (`perPixel`) or each template for all pixels (`perChannel`),
/// each tagged with its pixel (cell).
fn matrix_channels(
    insert: &Value,
    fixture: &Value,
    wheels: Option<&Map<String, Value>>,
) -> Vec<ChannelSpec> {
    let templates: Vec<&str> = insert
        .get("templateChannels")
        .and_then(Value::as_array)
        .map(|t| t.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let keys: Vec<String> = match insert.get("repeatFor") {
        Some(Value::Array(keys)) => keys
            .iter()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect(),
        _ => (1..=matrix_size(fixture).map_or(0, |(_, n)| n))
            .map(|i| i.to_string())
            .collect(),
    };
    let defs = fixture.get("templateChannels").and_then(Value::as_object);
    let spec = |cell: usize, template: &str| {
        let name = template.replace("$pixelKey", &keys[cell]);
        ChannelSpec {
            cell: cell as u16 + 1,
            ..channel_spec(&name, defs.and_then(|d| d.get(template)), wheels)
        }
    };
    let per_channel = str_of(insert, "channelOrder") == Some("perChannel");
    let mut out = Vec::new();
    if per_channel {
        for t in &templates {
            out.extend((0..keys.len()).map(|cell| spec(cell, t)));
        }
    } else {
        for cell in 0..keys.len() {
            out.extend(templates.iter().map(|t| spec(cell, t)));
        }
    }
    out
}

/// Reads an OFL fixture file; one profile per mode.
pub fn parse(json: &str) -> Result<Vec<Profile>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("Not a JSON file: {e}"))?;
    let name = str_of(&v, "name").ok_or("Not an Open Fixture Library fixture: no name.")?;
    let channels = v.get("availableChannels").and_then(Value::as_object);
    let wheels = v.get("wheels").and_then(Value::as_object);
    let modes = v
        .get("modes")
        .and_then(Value::as_array)
        .filter(|m| !m.is_empty())
        .ok_or("Not an Open Fixture Library fixture: no modes.")?;
    let categories: Vec<&str> = v
        .get("categories")
        .and_then(Value::as_array)
        .map(|c| c.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let mut out = Vec::new();
    for m in modes {
        let list = m
            .get("channels")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut specs: Vec<ChannelSpec> = Vec::new();
        for c in &list {
            match c.as_str() {
                Some(key) => specs.push(channel_spec(
                    key,
                    channels.and_then(|ch| ch.get(key)),
                    wheels,
                )),
                None if str_of(c, "insert") == Some("matrixChannels") => {
                    specs.extend(matrix_channels(c, &v, wheels));
                }
                None => specs.push(channel_spec("Unused", None, wheels)),
            }
        }
        let mode = str_of(m, "shortName")
            .or_else(|| str_of(m, "name"))
            .unwrap_or("mode");
        out.push(Profile {
            name: format!("{name} ({mode}, {} ch)", specs.len()),
            description: categories.join(", "),
            channels: specs,
            columns: matrix_size(&v).map_or(0, |(x, _)| x),
            rdm: v
                .get("rdm")
                .and_then(|r| r.get("modelId"))
                .and_then(Value::as_u64)
                .and_then(|m| u16::try_from(m).ok())
                .map(|model| RdmModel {
                    manufacturer: None,
                    model,
                    personality: m
                        .get("rdmPersonalityIndex")
                        .and_then(Value::as_u64)
                        .and_then(|x| u8::try_from(x).ok()),
                }),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A made-up laser in OFL format (not copied from the library).
    const LASER: &str = r#"{
      "name": "Party Laser",
      "categories": ["Laser"],
      "rdm": { "modelId": 7 },
      "availableChannels": {
        "Mode": { "defaultValue": 200, "capabilities": [
          { "dmxRange": [0, 99], "type": "Generic", "comment": "Off" },
          { "dmxRange": [100, 255], "type": "Generic", "comment": "DMX mode" } ] },
        "Pattern": { "capabilities": [
          { "dmxRange": [0, 9], "type": "Effect", "effectName": "Circle" },
          { "dmxRange": [10, 19], "type": "Effect", "effectName": "Tunnel" } ] },
        "Dimmer": { "capability": { "type": "Intensity" } },
        "Red": { "capability": { "type": "ColorIntensity", "color": "Red" } },
        "Shutter": { "capabilities": [
          { "dmxRange": [0, 9], "type": "ShutterStrobe", "shutterEffect": "Closed" },
          { "dmxRange": [10, 19], "type": "ShutterStrobe", "shutterEffect": "Open" },
          { "dmxRange": [20, 255], "type": "ShutterStrobe", "shutterEffect": "Strobe" } ] },
        "Zoom": { "capability": { "type": "Zoom", "angleStart": "10deg", "angleEnd": "40deg" } }
      },
      "modes": [
        { "name": "6-channel", "shortName": "6ch", "rdmPersonalityIndex": 2, "channels": ["Mode", "Pattern", "Dimmer", "Red", "Shutter", "Zoom"] },
        { "name": "2-channel", "channels": ["Pattern", null] }
      ]
    }"#;

    #[test]
    fn imports_modes_channels_and_ranges() {
        let p = parse(LASER).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].name, "Party Laser (6ch, 6 ch)");
        assert_eq!(p[0].description, "Laser");
        let c = &p[0].channels;
        assert_eq!(c[0].function, Channel::Other);
        assert_eq!(c[0].default, 200);
        assert_eq!(c[0].ranges[1].name, "DMX mode");
        assert_eq!(c[1].function, Channel::Pattern);
        assert_eq!(c[1].ranges[1].name, "Tunnel");
        assert_eq!((c[1].ranges[1].from, c[1].ranges[1].to), (10, 19));
        assert_eq!(c[2].function, Channel::Dimmer);
        assert_eq!(c[3].function, Channel::Red);
        // A shutter must stay open by default, not closed.
        assert_eq!(c[4].function, Channel::Other);
        assert_eq!(c[4].default, 10);
        assert_eq!(c[5].function, Channel::Zoom);
        assert_eq!(p[1].channels[1].function, Channel::Other);
        // RDM model and personality for auto-patch.
        let rdm = p[0].rdm.as_ref().unwrap();
        assert_eq!((rdm.model, rdm.personality), (7, Some(2)));
        assert_eq!(p[1].rdm.as_ref().unwrap().personality, None);
    }

    #[test]
    fn rejects_other_files() {
        assert!(parse("{}").is_err());
        assert!(parse("nope").is_err());
    }

    // A made-up 4-pixel bar in OFL matrix format.
    const BAR: &str = r#"{
      "name": "Party Bar",
      "categories": ["Pixel Bar"],
      "matrix": { "pixelCount": [4, 1, 1] },
      "availableChannels": { "Dimmer": { "capability": { "type": "Intensity" } } },
      "templateChannels": {
        "Red $pixelKey": { "capability": { "type": "ColorIntensity", "color": "Red" } },
        "Green $pixelKey": { "capability": { "type": "ColorIntensity", "color": "Green" } },
        "Blue $pixelKey": { "capability": { "type": "ColorIntensity", "color": "Blue" } }
      },
      "modes": [
        { "name": "13-channel", "channels": ["Dimmer", { "insert": "matrixChannels", "repeatFor": "eachPixelXYZ", "channelOrder": "perPixel", "templateChannels": ["Red $pixelKey", "Green $pixelKey", "Blue $pixelKey"] }] },
        { "name": "3-channel", "channels": [{ "insert": "matrixChannels", "repeatFor": ["Master"], "channelOrder": "perPixel", "templateChannels": ["Red $pixelKey", "Green $pixelKey", "Blue $pixelKey"] }] }
      ]
    }"#;

    #[test]
    fn imports_matrix_pixels() {
        let p = parse(BAR).unwrap();
        let bar = &p[0];
        assert_eq!(bar.channels.len(), 13);
        assert_eq!(bar.cells(), 4);
        assert_eq!(bar.columns, 4);
        assert_eq!(bar.channels[0].function, Channel::Dimmer);
        assert_eq!(
            (bar.channels[1].function, bar.channels[1].cell),
            (Channel::Red, 1)
        );
        assert_eq!(
            (bar.channels[12].function, bar.channels[12].cell),
            (Channel::Blue, 4)
        );
        assert_eq!(p[1].cells(), 1);
    }
}
