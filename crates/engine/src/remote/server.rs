//! HTTP API and WebSocket for the DJ remote. Every control endpoint needs a
//! session token from `/api/login`; without a password set in the desktop
//! app nobody can log in.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, Request, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::middleware;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use crate::engine::Engine;
use crate::player::Transition;

/// Returns (bytes, MIME type) for a path of the built web UI, e.g. `remote.html`.
pub type AssetResolver = Arc<dyn Fn(&str) -> Option<(Vec<u8>, String)> + Send + Sync>;

#[derive(Clone)]
struct AppState {
    engine: Arc<Engine>,
    assets: AssetResolver,
}

/// Running server; dropping it stops the server.
pub struct RemoteHandle {
    pub addr: SocketAddr,
    _stop: oneshot::Sender<()>,
}

/// Starts the server on `0.0.0.0:port` in its own runtime thread.
pub fn start(
    engine: Arc<Engine>,
    port: u16,
    assets: AssetResolver,
) -> std::io::Result<RemoteHandle> {
    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<std::io::Result<SocketAddr>>();
    std::thread::Builder::new()
        .name("remote-server".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            rt.block_on(async move {
                let listener = match tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
                    Ok(l) => l,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                let addr = listener.local_addr().expect("bound address");
                let _ = ready_tx.send(Ok(addr));
                let app = router(AppState { engine, assets });
                let _ = axum::serve(listener, app)
                    .with_graceful_shutdown(async {
                        let _ = stop_rx.await;
                    })
                    .await;
            });
        })?;
    let addr = ready_rx
        .recv()
        .map_err(|e| std::io::Error::other(e.to_string()))??;
    Ok(RemoteHandle {
        addr,
        _stop: stop_tx,
    })
}

fn router(state: AppState) -> Router {
    let protected = Router::new()
        .route("/api/state", get(get_state))
        .route("/api/switch", post(switch))
        .route("/api/next", post(next))
        .route("/api/pause", post(pause))
        .route("/api/crossfade", post(crossfade))
        .route("/api/ws", get(ws))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_token));
    Router::new()
        .route("/", get(|| async { Redirect::temporary("/remote.html") }))
        .route("/api/info", get(info))
        .route("/api/login", post(login))
        .merge(protected)
        .fallback(static_asset)
        .with_state(state)
}

#[derive(Deserialize)]
struct TokenQuery {
    token: Option<String>,
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

async fn require_token(
    State(s): State<AppState>,
    Query(q): Query<TokenQuery>,
    req: Request,
    next: middleware::Next,
) -> Response {
    // WebSockets cannot send headers from the browser, so they pass ?token=.
    let token = bearer(req.headers()).map(str::to_owned).or(q.token);
    match token {
        Some(t) if s.engine.remote_token_valid(&t) => next.run(req).await,
        _ => (StatusCode::UNAUTHORIZED, "login required").into_response(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    name: &'static str,
    version: &'static str,
    password_set: bool,
}

async fn info(State(s): State<AppState>) -> Json<Info> {
    let i = crate::info();
    Json(Info {
        name: i.name,
        version: i.version,
        password_set: s.engine.remote_password_set(),
    })
}

#[derive(Deserialize)]
struct Login {
    password: String,
}

#[derive(Serialize)]
struct Token {
    token: String,
}

async fn login(State(s): State<AppState>, Json(body): Json<Login>) -> Response {
    if !s.engine.remote_password_set() {
        return (
            StatusCode::FORBIDDEN,
            "Set a remote password in the desktop app first.",
        )
            .into_response();
    }
    let engine = s.engine.clone();
    let token = tokio::task::spawn_blocking(move || engine.remote_login(&body.password))
        .await
        .ok()
        .flatten();
    match token {
        Some(token) => Json(Token { token }).into_response(),
        None => {
            // Slow down guessing.
            tokio::time::sleep(Duration::from_millis(500)).await;
            (StatusCode::UNAUTHORIZED, "Wrong password.").into_response()
        }
    }
}

async fn get_state(State(s): State<AppState>) -> impl IntoResponse {
    Json(s.engine.player.state())
}

#[derive(Deserialize)]
struct Switch {
    index: usize,
    transition: Transition,
}

fn result(r: crate::Result<()>) -> Response {
    match r {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
}

async fn switch(State(s): State<AppState>, Json(b): Json<Switch>) -> Response {
    result(s.engine.player.switch_to(b.index, b.transition))
}

#[derive(Deserialize)]
struct NextBody {
    transition: Transition,
}

async fn next(State(s): State<AppState>, Json(b): Json<NextBody>) -> Response {
    result(s.engine.player.next(b.transition))
}

#[derive(Deserialize)]
struct Pause {
    paused: bool,
}

async fn pause(State(s): State<AppState>, Json(b): Json<Pause>) -> StatusCode {
    s.engine.player.set_paused(b.paused);
    StatusCode::NO_CONTENT
}

#[derive(Deserialize)]
struct Crossfade {
    secs: f64,
}

async fn crossfade(State(s): State<AppState>, Json(b): Json<Crossfade>) -> StatusCode {
    s.engine.set_crossfade(b.secs);
    StatusCode::NO_CONTENT
}

async fn ws(State(s): State<AppState>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(move |socket| push_state(socket, s.engine))
}

/// Sends the player state twice a second while it changes.
async fn push_state(mut socket: WebSocket, engine: Arc<Engine>) {
    let mut last = String::new();
    loop {
        let json = serde_json::to_string(&engine.player.state()).unwrap_or_default();
        if json != last {
            if socket
                .send(Message::Text(json.clone().into()))
                .await
                .is_err()
            {
                break;
            }
            last = json;
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(500)) => {}
            msg = socket.recv() => match msg {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            }
        }
    }
}

async fn static_asset(State(s): State<AppState>, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.contains("..") {
        return StatusCode::NOT_FOUND.into_response();
    }
    match (s.assets)(path) {
        Some((bytes, mime)) => ([(header::CONTENT_TYPE, mime)], bytes).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// MIME type from a file name (for asset resolvers that read from disk).
pub fn mime_for(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "json" | "webmanifest" => "application/json",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Track;
    use reqwest::StatusCode as S;

    fn assets() -> AssetResolver {
        Arc::new(|p: &str| {
            (p == "remote.html").then(|| (b"<h1>remote</h1>".to_vec(), mime_for(p).to_string()))
        })
    }

    fn engine_with_playlist() -> Arc<Engine> {
        let e = Engine::headless(None);
        e.player.set_playlist(vec![Track {
            id: "a".into(),
            path: "a.wav".into(),
            title: "A".into(),
            artist: None,
            album: None,
            genre: None,
            year: None,
            duration_secs: 10.0,
        }]);
        e
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn login_is_required_and_works() {
        let engine = engine_with_playlist();
        let h = start(engine.clone(), 0, assets()).unwrap();
        let base = format!("http://127.0.0.1:{}", h.addr.port());
        let c = reqwest::Client::new();

        // Static page and info are public.
        let r = c.get(format!("{base}/remote.html")).send().await.unwrap();
        assert_eq!(r.status(), S::OK);
        assert_eq!(r.text().await.unwrap(), "<h1>remote</h1>");

        // No password set yet: login is refused.
        let r = c
            .post(format!("{base}/api/login"))
            .json(&serde_json::json!({"password": "x"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::FORBIDDEN);

        engine.set_remote_password("party2026").unwrap();
        let r = c.get(format!("{base}/api/state")).send().await.unwrap();
        assert_eq!(r.status(), S::UNAUTHORIZED);

        let r = c
            .post(format!("{base}/api/login"))
            .json(&serde_json::json!({"password": "wrong"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::UNAUTHORIZED);

        let r = c
            .post(format!("{base}/api/login"))
            .json(&serde_json::json!({"password": "party2026"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::OK);
        let token = r.json::<serde_json::Value>().await.unwrap()["token"]
            .as_str()
            .unwrap()
            .to_string();

        let r = c
            .get(format!("{base}/api/state"))
            .bearer_auth(&token)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::OK);
        let state: serde_json::Value = r.json().await.unwrap();
        assert_eq!(state["playlist"][0]["title"], "A");

        let r = c
            .post(format!("{base}/api/switch"))
            .bearer_auth(&token)
            .json(&serde_json::json!({"index": 5, "transition": "fade"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::BAD_REQUEST);

        let r = c
            .post(format!("{base}/api/crossfade"))
            .bearer_auth(&token)
            .json(&serde_json::json!({"secs": 4}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::NO_CONTENT);
        assert_eq!(engine.player.state().crossfade_secs, 4.0);

        // A new password logs everybody out.
        engine.set_remote_password("newpass").unwrap();
        let r = c
            .get(format!("{base}/api/state"))
            .bearer_auth(&token)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::UNAUTHORIZED);
    }

    #[test]
    fn short_password_is_rejected() {
        let e = Engine::headless(None);
        assert!(e.set_remote_password("abc").is_err());
        assert!(!e.remote_password_set());
    }
}
