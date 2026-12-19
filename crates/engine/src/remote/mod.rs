//! Phone remote: HTTP + WebSocket server on the local network.

pub mod auth;
pub mod server;

pub use server::{start, AssetResolver, RemoteHandle};

use std::net::IpAddr;

/// Address phones on the same network can open, e.g. `http://192.168.1.20:8787/`.
pub fn lan_url(port: u16) -> String {
    let ip = local_ip_address::local_ip().unwrap_or(IpAddr::from([127, 0, 0, 1]));
    format!("http://{ip}:{port}/")
}

/// Host name announced on the local network (mDNS), so phones can open
/// `http://ai-disco.local:<port>/` instead of an IP address.
pub const MDNS_HOST: &str = "ai-disco.local";

/// The mDNS address of the server, e.g. `http://ai-disco.local:8787/`.
pub fn mdns_url(port: u16) -> String {
    format!("http://{MDNS_HOST}:{port}/")
}

/// Announces the server as `ai-disco.local` via mDNS. Returns the daemon,
/// which keeps announcing until it is shut down; `None` if the network
/// does not allow it (the IP address keeps working).
pub fn announce(port: u16) -> Option<mdns_sd::ServiceDaemon> {
    let ip = local_ip_address::local_ip().ok()?;
    let daemon = mdns_sd::ServiceDaemon::new()
        .map_err(|e| tracing::info!("mDNS unavailable: {e}"))
        .ok()?;
    let info = mdns_sd::ServiceInfo::new(
        "_http._tcp.local.",
        "AI Disco",
        &format!("{MDNS_HOST}."),
        ip,
        port,
        None::<std::collections::HashMap<String, String>>,
    )
    .ok()?;
    if let Err(e) = daemon.register(info) {
        tracing::info!("mDNS announcement failed: {e}");
        let _ = daemon.shutdown();
        return None;
    }
    Some(daemon)
}

/// QR code for a URL as an SVG string.
pub fn qr_svg(url: &str) -> String {
    qrcode::QrCode::new(url.as_bytes())
        .map(|c| {
            c.render::<qrcode::render::svg::Color>()
                .min_dimensions(200, 200)
                .dark_color(qrcode::render::svg::Color("#0d0b14"))
                .light_color(qrcode::render::svg::Color("#ffffff"))
                .build()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn qr_is_svg() {
        let svg = super::qr_svg("http://192.168.1.2:8787/");
        assert!(svg.contains("<svg"));
    }
}
