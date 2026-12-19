//! HTTP API and WebSocket for the DJ remote and the guest page. Every DJ
//! endpoint needs a session token from `/api/login`; without a password set
//! in the desktop app nobody can log in. Guest endpoints (`/api/guest/*`)
//! are public and only show titles and timing.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, Request, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::middleware;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use crate::engine::Engine;
use crate::player::Transition;
use crate::requests::{NewWish, WishError};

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
    /// Announces `ai-disco.local` while the server runs.
    pub mdns: Option<mdns_sd::ServiceDaemon>,
    _stop: oneshot::Sender<()>,
}

impl Drop for RemoteHandle {
    fn drop(&mut self) {
        if let Some(d) = self.mdns.take() {
            let _ = d.shutdown();
        }
    }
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
        mdns: if cfg!(test) {
            None
        } else {
            super::announce(addr.port())
        },
        addr,
        _stop: stop_tx,
    })
}

fn router(state: AppState) -> Router {
    let protected = Router::new()
        .route("/api/state", get(get_state))
        .route("/api/tempos", get(get_tempos))
        .route("/api/switch", post(switch))
        .route("/api/next", post(next))
        .route("/api/pause", post(pause))
        .route("/api/crossfade", post(crossfade))
        .route("/api/talk", post(talk))
        .route("/api/continue", post(continue_hold))
        .route("/api/lights/live", post(lights_live))
        .route("/api/lights/live", get(lights_live_state))
        .route("/api/ws", get(ws))
        .route("/api/wishes", get(wishes))
        .route("/api/wishes/{id}/approve", post(approve_wish))
        .route("/api/wishes/{id}/reject", post(reject_wish))
        .route("/api/wishes/{id}/dedication", post(decide_dedication))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_token));
    let screens = Router::new()
        .route("/api/show/ws", get(show_ws))
        .route("/api/show/screens", get(show_screens))
        .route("/api/show/lyrics/{id}", get(show_lyrics))
        .route("/api/show/guest-qr", get(show_guest_qr))
        .route("/media/video/{id}", get(video_file))
        .route("/media/loop/{id}", get(loop_file))
        .route("/media/image/{id}", get(image_file))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_key));
    Router::new()
        .route("/", get(|| async { Redirect::temporary("/remote.html") }))
        .route("/api/info", get(info))
        .route("/api/login", post(login))
        .route(
            "/guest",
            get(|| async { Redirect::temporary("/guest.html") }),
        )
        .route("/api/guest/queue", get(guest_queue))
        .route("/api/guest/wishes", get(guest_wishes).post(add_wish))
        .route("/api/guest/search", get(guest_search))
        .route("/api/guest/cart", post(add_cart))
        .route("/api/guest/votes", get(guest_votes).post(vote))
        .route("/api/guest/react", post(react))
        .merge(protected)
        .merge(screens)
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

async fn get_tempos(State(s): State<AppState>) -> impl IntoResponse {
    Json(s.engine.playlist_tempos())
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

#[derive(Deserialize)]
struct Talk {
    on: bool,
}

/// Push-to-talk from the phone: ducks the music while held.
async fn talk(State(s): State<AppState>, Json(b): Json<Talk>) -> StatusCode {
    s.engine.set_talking(b.on);
    StatusCode::NO_CONTENT
}

/// The held moment is over (e.g. the couple has arrived).
async fn continue_hold(State(s): State<AppState>) -> StatusCode {
    s.engine.continue_hold();
    StatusCode::NO_CONTENT
}

async fn lights_live(
    State(s): State<AppState>,
    Json(fx): Json<crate::lights::live::LiveFx>,
) -> StatusCode {
    s.engine.lights.live(fx);
    StatusCode::NO_CONTENT
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LiveState {
    active: Vec<&'static str>,
    strobe_allowed: bool,
}

async fn lights_live_state(State(s): State<AppState>) -> Json<LiveState> {
    Json(LiveState {
        active: s.engine.lights.status().live,
        strobe_allowed: s.engine.lights.config().show.strobe_allowed,
    })
}

async fn guest_queue(State(s): State<AppState>) -> Response {
    Json(s.engine.guest_queue()).into_response()
}

#[derive(Deserialize)]
struct GuestQuery {
    guest: String,
}

async fn guest_wishes(State(s): State<AppState>, Query(q): Query<GuestQuery>) -> Response {
    Json(s.engine.guest_wishes(&q.guest)).into_response()
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
}

/// Song suggestions for a guest's wish (library first, then YouTube or the
/// iTunes catalogue), see `songsearch.rs`.
async fn guest_search(State(s): State<AppState>, Query(q): Query<SearchQuery>) -> Response {
    if !s.engine.guest_settings().enabled {
        return StatusCode::FORBIDDEN.into_response();
    }
    let engine = s.engine.clone();
    match tokio::task::spawn_blocking(move || engine.search_songs(&q.q)).await {
        Ok(hits) => Json(hits).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn guest_votes(State(s): State<AppState>, Query(q): Query<GuestQuery>) -> Response {
    Json(s.engine.guest_votes(&q.guest)).into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VoteBody {
    guest: String,
    track_id: String,
    up: bool,
}

fn vote_error(e: crate::votes::VoteError) -> Response {
    use crate::votes::VoteError;
    let code = match e {
        VoteError::Closed => StatusCode::FORBIDDEN,
        VoteError::Unknown => StatusCode::NOT_FOUND,
        VoteError::Guest => StatusCode::BAD_REQUEST,
        VoteError::TooMany | VoteError::TooFast => StatusCode::TOO_MANY_REQUESTS,
    };
    (code, e.to_string()).into_response()
}

async fn vote(State(s): State<AppState>, Json(b): Json<VoteBody>) -> Response {
    match s.engine.vote(&b.guest, &b.track_id, b.up) {
        Ok(n) => Json(serde_json::json!({ "votes": n })).into_response(),
        Err(e) => vote_error(e),
    }
}

#[derive(Deserialize)]
struct ReactBody {
    guest: String,
    kind: crate::votes::Reaction,
}

async fn react(State(s): State<AppState>, Json(b): Json<ReactBody>) -> Response {
    match s.engine.react(&b.guest, b.kind) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => vote_error(e),
    }
}

async fn add_wish(State(s): State<AppState>, Json(w): Json<NewWish>) -> Response {
    match s.engine.add_wish(w) {
        Ok(w) => {
            let engine = s.engine.clone();
            let id = w.id;
            tokio::spawn(async move { engine.judge_wish(id).await });
            (StatusCode::CREATED, Json(serde_json::json!({ "id": id }))).into_response()
        }
        Err(e) => {
            let code = match e {
                WishError::Closed => StatusCode::FORBIDDEN,
                WishError::Length => StatusCode::BAD_REQUEST,
                WishError::TooMany | WishError::TooFast => StatusCode::TOO_MANY_REQUESTS,
            };
            (code, e.to_string()).into_response()
        }
    }
}

/// A kiosk guest sends several song wishes at once.
async fn add_cart(State(s): State<AppState>, Json(items): Json<Vec<NewWish>>) -> Response {
    match s.engine.add_wish_cart(items) {
        Ok(list) => {
            let ids: Vec<u64> = list.iter().map(|w| w.id).collect();
            let engine = s.engine.clone();
            let judge = ids.clone();
            tokio::spawn(async move {
                for id in judge {
                    engine.judge_wish(id).await;
                }
            });
            (StatusCode::CREATED, Json(serde_json::json!({ "ids": ids }))).into_response()
        }
        Err(e) => {
            let code = match e {
                WishError::Closed => StatusCode::FORBIDDEN,
                WishError::Length => StatusCode::BAD_REQUEST,
                WishError::TooMany | WishError::TooFast => StatusCode::TOO_MANY_REQUESTS,
            };
            (code, e.to_string()).into_response()
        }
    }
}

async fn wishes(State(s): State<AppState>) -> Response {
    Json(s.engine.wishes()).into_response()
}

fn text_result(r: Result<(), String>) -> Response {
    match r {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, e).into_response(),
    }
}

async fn approve_wish(State(s): State<AppState>, Path(id): Path<u64>) -> Response {
    text_result(s.engine.approve_wish(id))
}

#[derive(Deserialize)]
struct DedicationBody {
    show: bool,
}

async fn decide_dedication(
    State(s): State<AppState>,
    Path(id): Path<u64>,
    Json(b): Json<DedicationBody>,
) -> Response {
    text_result(s.engine.decide_dedication(id, b.show))
}

async fn reject_wish(State(s): State<AppState>, Path(id): Path<u64>) -> Response {
    text_result(s.engine.reject_wish(id))
}

#[derive(Deserialize)]
struct KeyQuery {
    key: Option<String>,
}

/// Screens (video outputs) authenticate with the key in their URL.
async fn require_key(
    State(s): State<AppState>,
    Query(q): Query<KeyQuery>,
    req: Request,
    next: middleware::Next,
) -> Response {
    match q.key {
        Some(k) if s.engine.video_key_valid(&k) => next.run(req).await,
        _ => (StatusCode::UNAUTHORIZED, "screen key required").into_response(),
    }
}

async fn show_screens(State(s): State<AppState>) -> Response {
    Json(s.engine.video_settings().screens).into_response()
}

/// QR code (SVG) of the guest wish page for the screen overlay. The port is
/// the one the screen used to reach this server.
async fn show_guest_qr(headers: HeaderMap) -> Response {
    let port = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.rsplit_once(':'))
        .and_then(|(_, p)| p.parse().ok())
        .unwrap_or(80);
    let url = format!("{}guest", super::lan_url(port));
    (
        [(header::CONTENT_TYPE, "image/svg+xml")],
        super::qr_svg(&url),
    )
        .into_response()
}

async fn image_file(State(s): State<AppState>, Path(id): Path<String>, req: Request) -> Response {
    use tower::ServiceExt;
    let Some((path, _)) = s.engine.image_file(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(r) = tower_http::services::ServeFile::new(path)
        .oneshot(req)
        .await;
    r.into_response()
}

/// A song's synced lyrics for karaoke screens (404 when it has none).
async fn show_lyrics(State(s): State<AppState>, Path(id): Path<String>) -> Response {
    match s.engine.lights.lyrics(&id) {
        Some(l) if !l.lines.is_empty() => Json(l.as_ref().clone()).into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn video_file(State(s): State<AppState>, Path(id): Path<String>, req: Request) -> Response {
    use tower::ServiceExt;
    let Some(path) = s.engine.video_path(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // ServeFile answers range requests, which browsers need to seek videos.
    // ServeFile cannot fail (its error type is `Infallible`).
    let Ok(r) = tower_http::services::ServeFile::new(path)
        .oneshot(req)
        .await;
    r.into_response()
}

/// A VJ loop of the visuals folder.
async fn loop_file(State(s): State<AppState>, Path(id): Path<String>, req: Request) -> Response {
    use tower::ServiceExt;
    let Some(path) = s.engine.loop_path(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(r) = tower_http::services::ServeFile::new(path)
        .oneshot(req)
        .await;
    r.into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoopTagsMessage {
    loop_tags: LoopTagsBody,
}

#[derive(Deserialize)]
struct LoopTagsBody {
    id: String,
    #[serde(flatten)]
    tags: crate::vj::LoopTags,
}

/// A screen's own projection mapping, dragged on the screen:
/// `{"setCorners": {"corners": [[x, y], …] | null}}`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CornersMessage {
    set_corners: CornersBody,
}

#[derive(Deserialize)]
struct CornersBody {
    corners: Option<crate::video::Corners>,
}

#[derive(Deserialize)]
struct ScreenQuery {
    screen: Option<String>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ScreenMessage {
    Frame {
        frame: Box<crate::video::ShowFrame>,
        screen: Option<crate::video::Screen>,
    },
    #[serde(rename_all = "camelCase")]
    Pong { client_ms: f64, server_ms: f64 },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ping {
    ping: f64,
}

/// Colours a screen sampled from a song's music video.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VideoPalette {
    track_id: String,
    colors: Vec<crate::palette::Rgb>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PaletteMessage {
    video_palette: VideoPalette,
}

async fn show_ws(
    State(s): State<AppState>,
    Query(q): Query<ScreenQuery>,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgrade.on_upgrade(move |socket| push_show(socket, s.engine, q.screen))
}

/// Sends show frames ten times a second and answers clock pings, so
/// screens (also on other computers) can follow the music.
async fn push_show(mut socket: WebSocket, engine: Arc<Engine>, screen: Option<String>) {
    let mut tick = tokio::time::interval(Duration::from_millis(100));
    loop {
        tokio::select! {
            _ = tick.tick() => {
                let sc = screen.as_ref().and_then(|id| {
                    engine.video_settings().screens.into_iter().find(|s| &s.id == id)
                });
                let msg = ScreenMessage::Frame { frame: Box::new(engine.show_frame()), screen: sc };
                let json = serde_json::to_string(&msg).unwrap_or_default();
                if socket.send(Message::Text(json.into())).await.is_err() {
                    break;
                }
            }
            msg = socket.recv() => match msg {
                Some(Ok(Message::Text(t))) => {
                    if let Ok(m) = serde_json::from_str::<PaletteMessage>(&t) {
                        let p = m.video_palette;
                        if let Some(pal) = crate::palette::sanitize(&p.colors, crate::palette::PaletteSource::Video) {
                            engine.lights.offer_palette(&p.track_id, pal);
                        }
                    } else if let (Some(id), Ok(m)) = (screen.as_ref(), serde_json::from_str::<CornersMessage>(&t)) {
                        engine.set_screen_corners(id, m.set_corners.corners);
                    } else if let Ok(m) = serde_json::from_str::<LoopTagsMessage>(&t) {
                        engine.offer_loop_tags(&m.loop_tags.id, m.loop_tags.tags);
                    } else if let Ok(p) = serde_json::from_str::<Ping>(&t) {
                        let pong = ScreenMessage::Pong { client_ms: p.ping, server_ms: engine.clock_ms() };
                        let json = serde_json::to_string(&pong).unwrap_or_default();
                        if socket.send(Message::Text(json.into())).await.is_err() {
                            break;
                        }
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            }
        }
    }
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

        let r = c
            .post(format!("{base}/api/talk"))
            .bearer_auth(&token)
            .json(&serde_json::json!({"on": true}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::NO_CONTENT);
        assert!(engine.mic_status().talking);

        let r = c
            .post(format!("{base}/api/continue"))
            .bearer_auth(&token)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::NO_CONTENT);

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

    fn song(id: &str, title: &str, genre: &str) -> Track {
        Track {
            id: id.into(),
            path: format!("{id}.wav").into(),
            title: title.into(),
            artist: Some("Band".into()),
            album: None,
            genre: Some(genre.into()),
            year: None,
            duration_secs: 180.0,
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn guests_wish_and_dj_approves() {
        // Local judging only: make sure no API key is used.
        std::env::remove_var("ANTHROPIC_API_KEY");
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::headless(Some(dir.path().join("settings.json")));
        engine.set_library_for_tests(vec![
            song("p1", "Sunny Day", "Pop"),
            song("p2", "Rainy Night", "Pop"),
            song("p3", "Golden Hour", "Pop"),
            song("c1", "La Mer", "Chanson"),
        ]);
        engine.player.set_playlist(vec![
            song("p1", "Sunny Day", "Pop"),
            song("p2", "Rainy Night", "Pop"),
        ]);
        engine.set_remote_password("party2026").unwrap();
        let h = start(engine.clone(), 0, assets()).unwrap();
        let base = format!("http://127.0.0.1:{}", h.addr.port());
        let c = reqwest::Client::new();

        let q: serde_json::Value = c
            .get(format!("{base}/api/guest/queue"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(q["open"], true);
        assert!(
            q.to_string().find("wav").is_none(),
            "no file paths for guests"
        );

        let wish = |text: &str, kind: &str, guest: &str| {
            c.post(format!("{base}/api/guest/wishes"))
                .json(&serde_json::json!({"guest": guest, "name": "Anna", "kind": kind, "text": text, "dedication": "For Tom!"}))
                .send()
        };
        let r = wish("golden hour", "song", "g1").await.unwrap();
        assert_eq!(r.status(), S::CREATED);
        let r = wish("chanson", "style", "g2").await.unwrap();
        assert_eq!(r.status(), S::CREATED);
        let r = wish("again", "song", "g1").await.unwrap();
        assert_eq!(r.status(), S::TOO_MANY_REQUESTS);

        // Wait for local judging.
        let mine = loop {
            let v: serde_json::Value = c
                .get(format!("{base}/api/guest/wishes?guest=g1"))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            if v[0]["status"] != "checking" {
                break v;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        assert_eq!(mine[0]["status"], "scheduled");
        assert_eq!(mine[0]["songs"][0], "Band – Golden Hour");
        let ids: Vec<String> = engine
            .player
            .state()
            .playlist
            .iter()
            .map(|t| t.id.clone())
            .collect();
        assert!(ids.contains(&"p3".to_string()));

        // The chanson does not fit the pop around: the DJ decides.
        let r = c.get(format!("{base}/api/wishes")).send().await.unwrap();
        assert_eq!(r.status(), S::UNAUTHORIZED);
        let token = engine.remote_login("party2026").unwrap();
        let all: serde_json::Value = loop {
            let v: serde_json::Value = c
                .get(format!("{base}/api/wishes"))
                .bearer_auth(&token)
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            if v[0]["status"] != "checking" {
                break v;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        assert_eq!(all[0]["text"], "chanson");
        assert_eq!(all[0]["status"], "needsApproval");
        let id = all[0]["id"].as_u64().unwrap();
        let r = c
            .post(format!("{base}/api/wishes/{id}/approve"))
            .bearer_auth(&token)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::NO_CONTENT);
        let ids: Vec<String> = engine
            .player
            .state()
            .playlist
            .iter()
            .map(|t| t.id.clone())
            .collect();
        assert!(ids.contains(&"c1".to_string()));

        // The DJ shows the dedication of the golden hour wish.
        let golden = all[1]["id"].as_u64().unwrap();
        assert_eq!(all[1]["dedication"], "For Tom!");
        assert_eq!(all[1]["dedicationStatus"], "pending");
        let r = c
            .post(format!("{base}/api/wishes/{golden}/dedication"))
            .bearer_auth(&token)
            .json(&serde_json::json!({"show": true}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::NO_CONTENT);
        assert_eq!(
            engine.wishes()[1].dedication_status,
            crate::requests::DedicationStatus::Approved
        );

        // Closed: no more wishes.
        let mut g = engine.guest_settings();
        g.enabled = false;
        engine.set_guest_settings(g);
        let r = wish("rainy", "song", "g3").await.unwrap();
        assert_eq!(r.status(), S::FORBIDDEN);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn screens_get_event_images_with_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::headless(Some(dir.path().join("settings.json")));
        let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]));
        let mut png = std::io::Cursor::new(Vec::new());
        img.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let png = png.into_inner();
        let file = dir.path().join("logo.png");
        std::fs::write(&file, &png).unwrap();
        let logo = engine.add_image(&file).unwrap();
        engine
            .update_image(
                &logo.id,
                crate::images::ImageUpdate {
                    tags: vec!["watermark".into()],
                    priority: 5,
                },
            )
            .unwrap();
        assert_eq!(
            engine.show_frame().watermark.as_deref(),
            Some(logo.id.as_str())
        );

        let key = engine.video_settings().key;
        let h = start(engine.clone(), 0, assets()).unwrap();
        let base = format!("http://127.0.0.1:{}", h.addr.port());
        let c = reqwest::Client::new();
        let url = format!("{base}/media/image/{}", logo.id);
        assert_eq!(c.get(&url).send().await.unwrap().status(), S::UNAUTHORIZED);
        let r = c.get(format!("{url}?key={key}")).send().await.unwrap();
        assert_eq!(r.status(), S::OK);
        assert_eq!(r.headers()["content-type"], "image/png");
        assert_eq!(r.bytes().await.unwrap().as_ref(), png.as_slice());
        let r = c
            .get(format!("{base}/media/image/none?key={key}"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::NOT_FOUND);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn screens_need_the_key_and_get_videos_with_ranges() {
        let dir = tempfile::tempdir().unwrap();
        let song = dir.path().join("Song.wav");
        std::fs::write(&song, b"").unwrap();
        std::fs::write(dir.path().join("Song.mp4"), b"0123456789").unwrap();
        let engine = Engine::headless(Some(dir.path().join("settings.json")));
        let mut t = song_track("s");
        t.path = song.clone();
        engine.set_library_for_tests(vec![t]);
        let key = engine.video_settings().key;
        assert_eq!(key.len(), 24, "a key is created on first start");
        let h = start(engine.clone(), 0, assets()).unwrap();
        let base = format!("http://127.0.0.1:{}", h.addr.port());
        let c = reqwest::Client::new();

        let r = c.get(format!("{base}/media/video/s")).send().await.unwrap();
        assert_eq!(r.status(), S::UNAUTHORIZED);
        let r = c
            .get(format!("{base}/api/show/guest-qr"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::UNAUTHORIZED);
        let r = c
            .get(format!("{base}/api/show/guest-qr?key={key}"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::OK);
        assert_eq!(r.headers()["content-type"], "image/svg+xml");
        assert!(r.text().await.unwrap().contains("<svg"));
        let r = c
            .get(format!("{base}/media/video/s?key=wrong"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::UNAUTHORIZED);
        let r = c
            .get(format!("{base}/media/video/s?key={key}"))
            .header("Range", "bytes=2-4")
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::PARTIAL_CONTENT);
        assert_eq!(r.text().await.unwrap(), "234");
        let r = c
            .get(format!("{base}/media/video/none?key={key}"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::NOT_FOUND);

        let screens: serde_json::Value = c
            .get(format!("{base}/api/show/screens?key={key}"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(screens[0]["id"], "1");

        // Lyrics need the key; songs without lyrics answer 404.
        let r = c
            .get(format!("{base}/api/show/lyrics/s"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::UNAUTHORIZED);
        let r = c
            .get(format!("{base}/api/show/lyrics/s?key={key}"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::NOT_FOUND);
        engine.lights.set_lyrics(
            "s",
            crate::lyrics::parse_lrc("[00:01.00]<00:01.00>Made <00:01.50>up\n"),
        );
        let lyrics: serde_json::Value = c
            .get(format!("{base}/api/show/lyrics/s?key={key}"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(lyrics["lines"][0]["words"][1]["text"], "up");

        // A new key locks out the old one.
        engine.new_video_key();
        let r = c
            .get(format!("{base}/api/show/screens?key={key}"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::UNAUTHORIZED);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ai_vj_cuts_loops_from_the_visuals_folder() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Tunnel.mp4"), b"loop").unwrap();
        let engine = Engine::headless(Some(dir.path().join("settings.json")));
        let mut v = engine.video_settings();
        v.loops_dir = Some(dir.path().to_path_buf());
        v.clip_mix = true;
        engine.set_video_settings(v);
        let pcm = std::sync::Arc::new(crate::decode::Pcm {
            rate: 48_000,
            samples: vec![0.0; 48_000 * 2],
        });
        engine
            .player
            .mixer()
            .lock()
            .unwrap()
            .play_now("x".into(), pcm);
        let vj = engine.show_frame().vj.unwrap();
        assert_eq!(vj.clips.len(), 1);
        assert!(!vj.clips[0].tagged);
        let id = vj.clips[0].id.clone();
        assert_eq!(engine.vj_loops()[0].name, "Tunnel");

        engine.offer_loop_tags(
            &id,
            crate::vj::LoopTags {
                colors: vec![[1.0, 0.0, 0.0]],
                brightness: 0.5,
                motion: 0.7,
            },
        );
        assert!(engine.show_frame().vj.unwrap().clips[0].tagged);

        let key = engine.video_settings().key;
        let h = start(engine.clone(), 0, assets()).unwrap();
        let base = format!("http://127.0.0.1:{}", h.addr.port());
        let c = reqwest::Client::new();
        let r = c
            .get(format!("{base}/media/loop/{id}"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::UNAUTHORIZED);
        let r = c
            .get(format!("{base}/media/loop/{id}?key={key}"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.text().await.unwrap(), "loop");

        // Off: generated visuals again.
        let mut v = engine.video_settings();
        v.clip_mix = false;
        engine.set_video_settings(v);
        assert!(engine.show_frame().vj.is_none());
    }

    #[test]
    fn screens_set_their_own_projection_mapping() {
        let e = Engine::headless(None);
        let m: CornersMessage = serde_json::from_str(
            r#"{"setCorners":{"corners":[[0.1,0],[0.9,0.05],[1,1],[0,0.95]]}}"#,
        )
        .unwrap();
        e.set_screen_corners("1", m.set_corners.corners);
        assert_eq!(
            e.video_settings().screens[0].corners,
            Some([[0.1, 0.0], [0.9, 0.05], [1.0, 1.0], [0.0, 0.95]])
        );
        // Other messages are no mapping (a ping must not reset it).
        assert!(serde_json::from_str::<CornersMessage>(r#"{"ping":1}"#).is_err());
        let m: CornersMessage = serde_json::from_str(r#"{"setCorners":{"corners":null}}"#).unwrap();
        e.set_screen_corners("1", m.set_corners.corners);
        assert_eq!(e.video_settings().screens[0].corners, None);
    }

    fn song_track(id: &str) -> Track {
        Track {
            id: id.into(),
            path: format!("{id}.wav").into(),
            title: id.into(),
            artist: None,
            album: None,
            genre: None,
            year: None,
            duration_secs: 10.0,
        }
    }

    #[test]
    fn show_frame_follows_the_mixer() {
        let e = Engine::headless(None);
        let f = e.show_frame();
        assert!(f.decks.is_empty());
        assert_eq!(f.camera, None, "no camera unless the DJ turns it on");
        let mut v = e.video_settings();
        v.camera.enabled = true;
        v.camera.mode = crate::video::CameraMode::Chorus;
        e.set_video_settings(v);
        assert_eq!(
            e.show_frame().camera.map(|c| c.mode),
            Some(crate::video::CameraMode::Chorus)
        );
        let pcm = std::sync::Arc::new(crate::decode::Pcm {
            rate: 48_000,
            samples: vec![0.0; 48_000 * 2],
        });
        e.player.mixer().lock().unwrap().play_now("x".into(), pcm);
        let f = e.show_frame();
        assert_eq!(f.decks.len(), 1);
        assert_eq!(f.decks[0].track_id, "x");
        assert!(!f.decks[0].has_video);
        assert!(f.at_ms >= 0.0);
        assert_eq!(f.dedication, None);

        // An approved dedication for the song that just started.
        let w = e
            .add_wish(crate::requests::NewWish {
                guest: "g".into(),
                name: "Max".into(),
                kind: crate::requests::WishKind::Song,
                text: "Song x".into(),
                dedication: "For Anna!".into(),
                pick: None,
            })
            .unwrap();
        e.apply_verdict(
            w.id,
            crate::requests::Verdict {
                fits: false,
                reason: String::new(),
                tracks: vec![song_track("x")],
            },
        );
        e.approve_wish(w.id).unwrap();
        assert_eq!(e.show_frame().dedication, None, "waits for the DJ");
        e.decide_dedication(w.id, true).unwrap();
        let d = e.show_frame().dedication.unwrap();
        assert_eq!((d.text.as_str(), d.name.as_str()), ("For Anna!", "Max"));
    }
}
