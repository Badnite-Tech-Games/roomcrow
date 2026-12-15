use crate::{api::Admin, audit, db, security, Shared};
use axum::{
    extract::{ws::Message, ws::WebSocket, ConnectInfo, State, WebSocketUpgrade},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{atomic::AtomicU64, atomic::Ordering, Mutex},
    time::Duration,
};
use tokio::sync::{broadcast, mpsc};

static CONN_ID: AtomicU64 = AtomicU64::new(1);

/// Live connections. A device id maps to its newest socket; admins share one broadcast.
pub struct Hub {
    // Bounded: a screen that stops reading loses messages (it refetches state every minute)
    // instead of growing server memory.
    devices: Mutex<HashMap<String, (u64, mpsc::Sender<String>)>>,
    admins: broadcast::Sender<String>,
    /// Last measured round trip per connected device, in ms.
    pub rtt: Mutex<HashMap<String, u32>>,
    /// Newest screenshot per device: (taken at, content type, bytes). Memory only, one per screen.
    pub shots: Mutex<HashMap<String, (i64, &'static str, Vec<u8>)>>,
    /// When the panel last asked each screen for a screenshot; uploads are accepted only within 60 s of it.
    pub shot_asked: Mutex<HashMap<String, i64>>,
    /// One-time codes from `/api/agent/handoff`: code -> (device token, issued at).
    pub handoffs: Mutex<HashMap<String, (String, i64)>>,
    /// Screen agents (`roomcrow --screen`, Linux/Windows): last poll time and queued commands.
    agents: Mutex<HashMap<String, (i64, Vec<Value>)>>,
    agent_wake: tokio::sync::Notify,
}

impl Hub {
    pub fn new() -> Self {
        Self {
            devices: Mutex::default(),
            admins: broadcast::channel(64).0,
            rtt: Mutex::default(),
            shots: Mutex::default(),
            shot_asked: Mutex::default(),
            handoffs: Mutex::default(),
            agents: Mutex::default(),
            agent_wake: tokio::sync::Notify::new(),
        }
    }

    /// An agent that polled within the last 40 s (polls hold 25 s).
    pub fn agent_online(&self, id: &str) -> bool {
        self.agents.lock().unwrap().get(id).is_some_and(|(at, _)| crate::db::now() - at < 40)
    }

    /// Queues a command for a screen's agent; false when none is polling. At most 20 wait.
    pub fn agent_send(&self, id: &str, msg: Value) -> bool {
        let mut a = self.agents.lock().unwrap();
        let ok = match a.get_mut(id) {
            Some((at, q)) if crate::db::now() - *at < 40 => {
                if q.len() >= 20 {
                    q.remove(0);
                }
                q.push(msg);
                true
            }
            _ => false,
        };
        drop(a);
        self.agent_wake.notify_waiters();
        ok
    }

    /// Long poll: returns queued commands at once, or waits up to `wait` for one.
    pub async fn agent_poll(&self, id: &str, wait: Duration) -> Vec<Value> {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            // Registered before the queue check, so a command queued in between still wakes us.
            let woke = self.agent_wake.notified();
            {
                let mut a = self.agents.lock().unwrap();
                let e = a.entry(id.to_string()).or_insert((0, vec![]));
                e.0 = crate::db::now();
                if !e.1.is_empty() {
                    return std::mem::take(&mut e.1);
                }
            }
            if tokio::time::timeout_at(deadline, woke).await.is_err() {
                return vec![];
            }
        }
    }

    pub fn agent_forget(&self, id: &str) {
        self.agents.lock().unwrap().remove(id);
        self.shots.lock().unwrap().remove(id);
        self.shot_asked.lock().unwrap().remove(id);
    }

    pub fn send(&self, id: &str, msg: &Value) -> bool {
        self.devices.lock().unwrap().get(id).is_some_and(|(_, tx)| tx.try_send(msg.to_string()).is_ok())
    }

    /// Drop a device's socket (its loop ends when the sender goes away).
    pub fn kick(&self, id: &str) {
        self.devices.lock().unwrap().remove(id);
        self.rtt.lock().unwrap().remove(id);
    }

    pub fn online(&self, id: &str) -> bool {
        self.devices.lock().unwrap().contains_key(id)
    }

    /// Every display refetches its state (branding or weather changed).
    pub fn refresh_all(&self) {
        let msg = json!({ "t": "refresh" }).to_string();
        for (_, tx) in self.devices.lock().unwrap().values() {
            let _ = tx.try_send(msg.clone());
        }
        self.changed();
    }

    /// Tell open admin panels to refetch.
    pub fn changed(&self) {
        let _ = self.admins.send(json!({ "t": "changed" }).to_string());
    }
}

/// Push a refresh to every display in a room and to the panels.
pub async fn notify_room(st: &Shared, room_id: i64) {
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM devices WHERE room_id = ?")
        .bind(room_id)
        .fetch_all(&st.db)
        .await
        .unwrap_or_default();
    for id in ids {
        st.hub.send(&id, &json!({ "t": "refresh" }));
    }
    st.hub.changed();
}

pub async fn device_ws(ws: WebSocketUpgrade, ConnectInfo(addr): ConnectInfo<SocketAddr>, State(st): State<Shared>) -> Response {
    let ip = security::canonical(addr.ip());
    // Each attempt holds a socket and costs a token lookup: cap them per address.
    if !st.limiter.hit(ip, "ws", 30, Duration::from_secs(60)) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    ws.max_message_size(4096).on_upgrade(move |s| device_conn(st, s, ip))
}

/// What a screen reports about itself in each heartbeat. Bounded before storage.
#[derive(Deserialize, Serialize, Default, PartialEq, Clone)]
pub struct Health {
    v: Option<String>,
    ua: Option<String>,
    w: Option<u32>,
    h: Option<u32>,
    up: Option<u64>,
    mem: Option<u32>,
    bat: Option<u8>,
    chg: Option<bool>,
    err: Option<String>,
    errs: Option<u32>,
    os: Option<String>,
    model: Option<String>,
    app: Option<String>,
    /// Set by the server from the connection, never taken from the client.
    #[serde(skip_deserializing)]
    ip: Option<String>,
}

impl Health {
    fn parse(v: &Value) -> Option<Self> {
        let mut h: Health = serde_json::from_value(v.clone()).ok()?;
        let clip = |s: &mut Option<String>, n: usize| *s = s.take().map(|x| x.chars().take(n).collect());
        clip(&mut h.v, 32);
        clip(&mut h.ua, 200);
        clip(&mut h.err, 200);
        clip(&mut h.os, 40);
        clip(&mut h.model, 40);
        clip(&mut h.app, 40);
        h.bat = h.bat.map(|b| b.min(100));
        Some(h)
    }
}

async fn device_conn(st: Shared, mut sock: WebSocket, ip: IpAddr) {
    // The token arrives in the first frame, not the URL, so it never lands in access logs.
    let token = match tokio::time::timeout(Duration::from_secs(10), sock.recv()).await {
        Ok(Some(Ok(Message::Text(t)))) => serde_json::from_str::<Value>(t.as_str())
            .ok()
            .and_then(|v| v["token"].as_str().map(String::from)),
        _ => None,
    };
    let dev: Option<(String, String, bool)> = match token {
        Some(t) => sqlx::query_as("SELECT id, name, paired FROM devices WHERE token_hash = ?")
            .bind(db::sha256(&t))
            .fetch_optional(&st.db)
            .await
            .ok()
            .flatten(),
        None => None,
    };
    let Some((id, name, paired)) = dev else {
        if st.limiter.hit(ip, "ws-auth-log", 1, Duration::from_secs(600)) {
            audit::record(&st, "anon", Some(ip), "security.device_auth_failed", None, Value::Null).await;
        }
        let _ = sock.send(Message::Text(json!({ "t": "auth_failed" }).to_string().into())).await;
        return;
    };

    let conn = CONN_ID.fetch_add(1, Ordering::Relaxed);
    let (tx, mut rx) = mpsc::channel(64);
    // Replacing an older socket drops its sender, which ends that connection's loop.
    st.hub.devices.lock().unwrap().insert(id.clone(), (conn, tx));
    let since = db::now();
    let _ = sqlx::query("UPDATE devices SET last_seen = ?1, connected_at = ?1 WHERE id = ?2").bind(since).bind(&id).execute(&st.db).await;
    let actor = format!("ekran:{name}");
    if paired {
        audit::record(&st, &actor, Some(ip), "device.connect", Some(&id), Value::Null).await;
    }
    st.hub.changed();

    let mut touched = tokio::time::Instant::now();
    let mut last_rx = tokio::time::Instant::now();
    let mut last_err_log: Option<tokio::time::Instant> = None;
    // Random nonce, timed with a monotonic clock: a client can neither guess nor fake its latency.
    let mut pending_ping: Option<(u64, tokio::time::Instant)> = None;
    let mut health: Option<Health> = None;
    let mut ping = tokio::time::interval(Duration::from_secs(30));
    let (mut sink, mut stream) = sock.split();
    let reason = loop {
        tokio::select! {
            out = rx.recv() => match out {
                // A client that cannot take a frame in 10 s is gone; don't let it pin the loop.
                Some(s) => match tokio::time::timeout(Duration::from_secs(10), sink.send(Message::Text(s.into()))).await {
                    Ok(Ok(())) => {}
                    _ => break "yazma zaman aşımı",
                },
                None => break "yeni bağlantı ya da eşleştirme kaldırıldı",
            },
            _ = ping.tick() => {
                let nonce = rand::random::<u64>() >> 11; // fits a JS number exactly
                pending_ping = Some((nonce, tokio::time::Instant::now()));
                let m = json!({ "t": "ping", "ts": nonce }).to_string();
                if !matches!(tokio::time::timeout(Duration::from_secs(10), sink.send(Message::Text(m.into()))).await, Ok(Ok(()))) {
                    break "yazma zaman aşımı";
                }
            },
            inc = stream.next() => match inc {
                Some(Ok(Message::Text(t))) => {
                    last_rx = tokio::time::Instant::now();
                    let v: Value = serde_json::from_str(t.as_str()).unwrap_or_default();
                    match v["t"].as_str() {
                        // Only an echo of the last ping counts, so a client cannot invent its latency.
                        Some("pong") => if let Some((_, sent)) = pending_ping.filter(|(n, _)| v["ts"].as_u64() == Some(*n)) {
                            let rtt = sent.elapsed().as_millis().min(60_000) as u32;
                            st.hub.rtt.lock().unwrap().insert(id.clone(), rtt);
                            pending_ping = None;
                        },
                        // Unpaired screens have nothing to report and must not write to the DB.
                        Some("hb") if paired => if let Some(mut h) = Health::parse(&v) {
                            h.ip = Some(ip.to_string());
                            // Errors are worth seeing at once; everything else at most every 30 s.
                            // Bounded either way: one error entry a minute, one health write per 5 s.
                            let new_err = h.err.is_some() && health.as_ref().is_none_or(|o| o.err != h.err);
                            if new_err && last_err_log.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
                                audit::record(&st, &actor, Some(ip), "device.error", Some(&id), json!({ "error": h.err })).await;
                                last_err_log = Some(tokio::time::Instant::now());
                            }
                            let due = touched.elapsed() > if new_err { Duration::from_secs(5) } else { Duration::from_secs(30) };
                            if due {
                                let _ = sqlx::query("UPDATE devices SET last_seen = ?, health = ? WHERE id = ?")
                                    .bind(db::now())
                                    .bind(serde_json::to_string(&h).ok())
                                    .bind(&id)
                                    .execute(&st.db)
                                    .await;
                                touched = tokio::time::Instant::now();
                                st.hub.changed();
                            }
                            health = Some(h);
                        },
                        _ => {}
                    }
                }
                Some(Ok(Message::Close(_))) | None => break "istemci kapattı",
                Some(Err(_)) => break "bağlantı hatası",
                Some(Ok(_)) => last_rx = tokio::time::Instant::now(),
            },
            // Clients heartbeat every 20 s; silence means a dead link. A fixed deadline, so
            // the ping and outgoing branches cannot keep pushing it back.
            _ = tokio::time::sleep_until(last_rx + Duration::from_secs(60)) => break "60 sn sessizlik",
        }
    };

    {
        let mut map = st.hub.devices.lock().unwrap();
        if map.get(&id).is_some_and(|(c, _)| *c == conn) {
            map.remove(&id);
            st.hub.rtt.lock().unwrap().remove(&id);
        }
    }
    let _ = sqlx::query("UPDATE devices SET last_seen = ? WHERE id = ?").bind(db::now()).bind(&id).execute(&st.db).await;
    if paired {
        let detail = json!({ "reason": reason, "seconds": db::now() - since });
        audit::record(&st, &actor, Some(ip), "device.disconnect", Some(&id), detail).await;
    }
    st.hub.changed();
}


pub async fn admin_ws(_: Admin, headers: HeaderMap, ws: WebSocketUpgrade, State(st): State<Shared>) -> Response {
    let cookies = headers.clone();
    // Block cross-site WebSocket hijacking: the page must come from this host.
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
    let origin_ok = headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .is_none_or(|o| o.split_once("://").is_some_and(|(_, h)| h == host));
    if !origin_ok {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.on_upgrade(move |mut sock| async move {
        let mut rx = st.hub.admins.subscribe();
        // Logout or expiry must also end the live feed.
        // The first tick fires at once, so a session revoked during the upgrade is caught too.
        let mut recheck = tokio::time::interval(Duration::from_secs(60));
        loop {
            tokio::select! {
                _ = recheck.tick() => if !crate::api::session_valid(&st, &cookies).await.unwrap_or(false) { break },
                m = rx.recv() => match m {
                    Ok(s) => if !matches!(tokio::time::timeout(Duration::from_secs(10), sock.send(Message::Text(s.into()))).await, Ok(Ok(()))) { break },
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                },
                m = sock.recv() => if !matches!(m, Some(Ok(ref msg)) if !matches!(msg, Message::Close(_))) { break },
            }
        }
    })
}
