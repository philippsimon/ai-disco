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
