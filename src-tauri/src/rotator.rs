//! Azimuth control of PstRotator over its UDP interface.
//!
//! PstRotator listens on a UDP port (default 12000) and reports the antenna
//! position on the next port. UDP Control must be enabled in PstRotator.

use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;

pub const STATUS_EVENT: &str = "rotator-status";

const POLL: Duration = Duration::from_secs(1);
const REPLY_WAIT: Duration = Duration::from_millis(800);
const MISS_LIMIT: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RotatorConfig {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
}

impl Default for RotatorConfig {
    fn default() -> Self {
        RotatorConfig {
            enabled: false,
            host: "127.0.0.1".into(),
            port: 12000,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RotatorStatus {
    pub enabled: bool,
    pub connected: bool,
    pub azimuth: Option<f64>,
    pub target: Option<f64>,
    pub error: Option<String>,
}

enum Command {
    Set(f64),
    Stop,
}

#[derive(Default)]
pub struct Rotator {
    task: Mutex<Option<JoinHandle<()>>>,
    status: Arc<Mutex<RotatorStatus>>,
    outbox: Mutex<Option<mpsc::UnboundedSender<Command>>>,
    /// Whether the operator has turned rotator control on.
    on: Mutex<bool>,
}

fn publish(app: &AppHandle, shared: &Mutex<RotatorStatus>, status: RotatorStatus) {
    {
        let mut cur = shared.lock().unwrap();
        if *cur == status {
            return;
        }
        *cur = status.clone();
    }
    let _ = app.emit(STATUS_EVENT, status);
}

/// Azimuth from a PstRotator reply: `AZ:123.4`, or a bare number.
pub fn parse_azimuth(s: &str) -> Option<f64> {
    let s = s.trim().trim_end_matches('\0');
    let rest = s
        .strip_prefix("AZ:")
        .or_else(|| s.strip_prefix("az:"))
        .unwrap_or(s)
        .trim();
    let token = rest.split(|c: char| c.is_whitespace() || c == '<').next()?;
    let n: f64 = token.parse().ok()?;
    n.is_finite().then(|| wrap_az(n))
}

fn wrap_az(az: f64) -> f64 {
    (az % 360.0 + 360.0) % 360.0
}

fn bind_recv(port: u16) -> Result<UdpSocket, String> {
    use socket2::{Domain, Protocol, Socket, Type};
    let fail = |e: std::io::Error| format!("Cannot listen on UDP {port} for PstRotator replies: {e}");
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP)).map_err(fail)?;
    socket.set_reuse_address(true).map_err(fail)?;
    socket.set_nonblocking(true).map_err(fail)?;
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    socket.bind(&addr.into()).map_err(fail)?;
    UdpSocket::from_std(socket.into()).map_err(fail)
}

async fn send(sock: &UdpSocket, dest: SocketAddr, body: &str) -> Result<(), String> {
    sock.send_to(body.as_bytes(), dest)
        .await
        .map(|_| ())
        .map_err(|e| format!("PstRotator: {e}"))
}

fn drain(recv: &UdpSocket) {
    let mut buf = [0u8; 256];
    while recv.try_recv_from(&mut buf).is_ok() {}
}

async fn query_az(send_sock: &UdpSocket, recv: &UdpSocket, dest: SocketAddr) -> Result<f64, String> {
    drain(recv);
    send(send_sock, dest, "<PST>AZ?</PST>").await?;
    let mut buf = [0u8; 256];
    let deadline = tokio::time::Instant::now() + REPLY_WAIT;
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            return Err("No reply from PstRotator. Enable UDP Control and check the port.".into());
        }
        match tokio::time::timeout(left, recv.recv_from(&mut buf)).await {
            Ok(Ok((n, from))) if from.ip() == dest.ip() => {
                let text = String::from_utf8_lossy(&buf[..n]);
                if let Some(az) = parse_azimuth(&text) {
                    return Ok(az);
                }
            }
            Ok(Ok(_)) => {}
            Ok(Err(e)) => return Err(format!("PstRotator: {e}")),
            Err(_) => {
                return Err("No reply from PstRotator. Enable UDP Control and check the port.".into());
            }
        }
    }
}

async fn run(
    app: AppHandle,
    cfg: RotatorConfig,
    shared: Arc<Mutex<RotatorStatus>>,
    mut outbox: mpsc::UnboundedReceiver<Command>,
) {
    let dest = match tokio::net::lookup_host((cfg.host.as_str(), cfg.port)).await {
        Ok(mut addrs) => addrs.find(|a| a.is_ipv4()),
        Err(e) => {
            publish(
                &app,
                &shared,
                RotatorStatus {
                    enabled: true,
                    error: Some(format!("PstRotator host: {e}")),
                    ..Default::default()
                },
            );
            return;
        }
    };
    let Some(dest) = dest else {
        publish(
            &app,
            &shared,
            RotatorStatus {
                enabled: true,
                error: Some("PstRotator needs an IPv4 address.".into()),
                ..Default::default()
            },
        );
        return;
    };

    let send_sock = match UdpSocket::bind("0.0.0.0:0").await {
        Ok(s) => s,
        Err(e) => {
            publish(
                &app,
                &shared,
                RotatorStatus {
                    enabled: true,
                    error: Some(format!("PstRotator: {e}")),
                    ..Default::default()
                },
            );
            return;
        }
    };
    let Some(recv_port) = cfg.port.checked_add(1) else {
        publish(
            &app,
            &shared,
            RotatorStatus {
                enabled: true,
                error: Some("PstRotator port must be below 65535 so replies can use the next port.".into()),
                ..Default::default()
            },
        );
        return;
    };
    let recv_sock = match bind_recv(recv_port) {
        Ok(s) => s,
        Err(e) => {
            publish(
                &app,
                &shared,
                RotatorStatus {
                    enabled: true,
                    error: Some(e),
                    ..Default::default()
                },
            );
            return;
        }
    };

    let mut misses = 0u32;
    let mut target = None;
    let mut wait = Duration::ZERO;
    loop {
        tokio::select! {
            Some(cmd) = outbox.recv() => {
                let result = match cmd {
                    Command::Set(az) => {
                        let az = wrap_az(az);
                        target = Some(az);
                        send(
                            &send_sock,
                            dest,
                            &format!("<PST><TRACK>0</TRACK><AZIMUTH>{az:.1}</AZIMUTH></PST>"),
                        )
                        .await
                    }
                    Command::Stop => {
                        target = None;
                        send(&send_sock, dest, "<PST><STOP>1</STOP></PST>").await
                    }
                };
                if let Err(e) = result {
                    publish(
                        &app,
                        &shared,
                        RotatorStatus {
                            enabled: true,
                            target,
                            error: Some(e),
                            ..Default::default()
                        },
                    );
                }
            }
            _ = tokio::time::sleep(wait) => {
                wait = POLL;
                match query_az(&send_sock, &recv_sock, dest).await {
                    Ok(az) => {
                        misses = 0;
                        publish(
                            &app,
                            &shared,
                            RotatorStatus {
                                enabled: true,
                                connected: true,
                                azimuth: Some(az),
                                target,
                                error: None,
                            },
                        );
                    }
                    Err(e) => {
                        misses += 1;
                        if misses >= MISS_LIMIT {
                            publish(
                                &app,
                                &shared,
                                RotatorStatus {
                                    enabled: true,
                                    target,
                                    error: Some(e),
                                    ..Default::default()
                                },
                            );
                        }
                    }
                }
            }
        }
    }
}

impl Rotator {
    pub fn start(&self, app: AppHandle, cfg: RotatorConfig) {
        self.halt(&app, false);
        *self.on.lock().unwrap() = cfg.enabled;
        if !cfg.enabled {
            return;
        }
        publish(
            &app,
            &self.status,
            RotatorStatus {
                enabled: true,
                ..Default::default()
            },
        );
        let shared = self.status.clone();
        let (tx, rx) = mpsc::unbounded_channel();
        *self.outbox.lock().unwrap() = Some(tx);
        let handle = tauri::async_runtime::spawn(run(app, cfg, shared, rx));
        *self.task.lock().unwrap() = Some(handle);
    }

    pub fn set_azimuth(&self, az: f64) -> Result<(), String> {
        self.send(Command::Set(az))
    }

    pub fn stop_rotor(&self) -> Result<(), String> {
        self.send(Command::Stop)
    }

    fn send(&self, cmd: Command) -> Result<(), String> {
        self.outbox
            .lock()
            .unwrap()
            .as_ref()
            .ok_or_else(|| "Rotator is not connected.".to_string())?
            .send(cmd)
            .map_err(|_| "Rotator is not connected.".to_string())
    }

    /// Stop talking to PstRotator. The panel stays if control is still enabled.
    pub fn disconnect(&self, app: &AppHandle) {
        let enabled = *self.on.lock().unwrap();
        self.halt(app, enabled);
    }

    /// Stop and hide rotator control.
    pub fn stop(&self, app: &AppHandle) {
        *self.on.lock().unwrap() = false;
        self.halt(app, false);
    }

    fn halt(&self, app: &AppHandle, enabled: bool) {
        if let Some(h) = self.task.lock().unwrap().take() {
            h.abort();
        }
        *self.outbox.lock().unwrap() = None;
        publish(
            app,
            &self.status,
            RotatorStatus {
                enabled,
                ..Default::default()
            },
        );
    }

    pub fn status(&self) -> RotatorStatus {
        self.status.lock().unwrap().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_azimuth_replies() {
        assert_eq!(parse_azimuth("AZ:85.0\r"), Some(85.0));
        assert_eq!(parse_azimuth("AZ:0"), Some(0.0));
        assert_eq!(parse_azimuth("  270  "), Some(270.0));
        assert_eq!(parse_azimuth("AZ:360"), Some(0.0));
        assert_eq!(parse_azimuth("EL:12"), None);
        assert!(parse_azimuth("").is_none());
    }

    #[test]
    fn default_is_off() {
        let cfg = RotatorConfig::default();
        assert!(!cfg.enabled);
        assert_eq!(cfg.host, "127.0.0.1");
        assert_eq!(cfg.port, 12000);
    }
}
