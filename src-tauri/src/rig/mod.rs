pub mod flex;
mod flrig;
pub mod hamlib;
mod numato;
mod rigctld;
pub mod tci;

use crate::bands;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::async_runtime::JoinHandle;
use tokio::sync::{Notify, mpsc};
use tauri::{AppHandle, Emitter, Manager};

pub const STATUS_EVENT: &str = "rig-status";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RigKind {
    #[default]
    None,
    /// A radio on a serial or USB port, through a rigctld we start ourselves.
    Hamlib,
    Rigctld,
    Flrig,
    /// ExpertSDR / cudaSDR Transceiver Control Interface.
    Tci,
    /// FlexRadio 6000, 8000 and Aurora series over the SmartSDR API.
    Flex,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RigConfig {
    pub kind: RigKind,
    pub host: String,
    pub port: u16,
    pub poll_ms: u64,
    /// TCI and FlexRadio: mark logged contacts on the SDR's band display.
    pub spots: bool,
    /// Hamlib: rig model number, serial port and baud rate (0 for the radio's default).
    pub model: u32,
    pub serial_port: String,
    pub baud: u32,
    /// Hamlib: extra rigctld options, e.g. `--set-conf=civaddr=0xA2`.
    pub rigctld_args: String,
    /// Microwave transverters driven from the radio's IF.
    pub transverters: Vec<Transverter>,
    /// Radio frequencies treated as a transverter IF while a transverter is selected.
    pub if_low_mhz: f64,
    pub if_high_mhz: f64,
    /// How the transverter in use is chosen.
    pub band_switch: BandSwitch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transverter {
    pub band: String,
    /// Added to the radio's frequency: 10224 turns a 144 MHz IF into 10368 MHz.
    pub offset_mhz: f64,
    /// Band switch position that selects this transverter.
    pub code: Option<u8>,
}

impl Default for Transverter {
    fn default() -> Self {
        Transverter { band: String::new(), offset_mhz: 0.0, code: None }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BandSwitch {
    /// The band picked on the entry line selects the transverter.
    #[default]
    Manual,
    /// A rotary switch wired to a Numato Lab USB GPIO board.
    Numato {
        port: String,
        #[serde(default = "default_pins")]
        pins: u8,
        /// Inputs read low in the selected position (switch to ground, pull-ups).
        #[serde(default)]
        invert: bool,
    },
}

fn default_pins() -> u8 {
    4
}

impl Default for RigConfig {
    fn default() -> Self {
        RigConfig {
            kind: RigKind::None,
            host: "127.0.0.1".into(),
            port: 4532,
            poll_ms: 500,
            spots: true,
            model: 0,
            serial_port: String::new(),
            baud: 0,
            rigctld_args: String::new(),
            transverters: Vec::new(),
            if_low_mhz: 144.0,
            if_high_mhz: 148.0,
            band_switch: BandSwitch::Manual,
        }
    }
}

impl RigConfig {
    fn transverter(&self, band: &str) -> Option<&Transverter> {
        let band = bands::canonical(band);
        self.transverters.iter().find(|t| bands::canonical(&t.band) == band)
    }

    /// The radio frequency for a contact logged at `hz` on `band`, for marking it on an SDR.
    pub fn radio_hz(&self, band: &str, hz: u64) -> u64 {
        match self.transverter(band) {
            Some(t) => (hz as f64 - t.offset_mhz * 1e6).round().max(0.0) as u64,
            None => hz,
        }
    }
}

/// The frequency on the air for a radio at `hz`, and the transverter that put it
/// there. The radio's own frequency stands when it is outside the IF range, so
/// 23 cm straight from the radio still logs as 23 cm.
pub fn apply_transverter<'a>(hz: u64, active: Option<&str>, cfg: &'a RigConfig) -> (u64, Option<&'a Transverter>) {
    let Some(t) = active.and_then(|b| cfg.transverter(b)) else {
        return (hz, None);
    };
    let mhz = hz as f64 / 1e6;
    if mhz < cfg.if_low_mhz || mhz > cfg.if_high_mhz {
        return (hz, None);
    }
    let rf = hz as f64 + t.offset_mhz * 1e6;
    if rf <= 0.0 {
        return (hz, None);
    }
    (rf.round() as u64, Some(t))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RigStatus {
    pub connected: bool,
    pub freq_hz: Option<u64>,
    pub band: Option<String>,
    /// Contest mode (PH, CW, RY, DG) derived from the radio's mode.
    pub mode: Option<String>,
    pub rig_mode: Option<String>,
    pub error: Option<String>,
    /// The radio's own frequency when a transverter is in use.
    pub if_hz: Option<u64>,
    pub transverter: Option<String>,
    /// Position the band switch reads, and why it can't be read.
    pub switch_code: Option<u8>,
    pub switch_error: Option<String>,
    /// The band the switch is set to. The entry line moves to it when the switch turns.
    pub switch_band: Option<String>,
}

/// Which transverter is in use: the band picked by hand, or the switch position.
#[derive(Debug, Clone, Default)]
struct Selection {
    manual: Option<String>,
    switch: numato::Reading,
}

impl Selection {
    fn active(&self, cfg: &RigConfig) -> Option<String> {
        match cfg.band_switch {
            BandSwitch::Manual => self.manual.clone(),
            BandSwitch::Numato { .. } => self.switch_band(cfg),
        }
    }

    fn switch_band(&self, cfg: &RigConfig) -> Option<String> {
        let code = self.switch.code?;
        cfg.transverters.iter().find(|t| t.code == Some(code)).map(|t| bands::canonical(&t.band))
    }

    /// The band switch part of the status, with or without a radio.
    fn status(&self, cfg: &RigConfig) -> RigStatus {
        RigStatus {
            switch_code: self.switch.code,
            switch_error: self.switch.error.clone(),
            switch_band: self.switch_band(cfg),
            ..Default::default()
        }
    }
}

/// What to show for a radio at `hz` in `rig_mode`, through the selected transverter.
fn tuned(cfg: &RigConfig, sel: &Selection, hz: u64, rig_mode: String) -> RigStatus {
    let active = sel.active(cfg);
    let (rf, xvtr) = apply_transverter(hz, active.as_deref(), cfg);
    RigStatus {
        connected: true,
        freq_hz: Some(rf),
        band: match xvtr {
            Some(t) => Some(bands::canonical(&t.band)),
            None => bands::from_khz(rf as f64 / 1000.0).map(|b| b.name.to_string()),
        },
        mode: contest_mode(&rig_mode).map(str::to_string),
        rig_mode: Some(rig_mode),
        error: None,
        if_hz: xvtr.map(|_| hz),
        transverter: xvtr.map(|t| bands::canonical(&t.band)),
        ..sel.status(cfg)
    }
}

/// Map a Hamlib or FLRig mode name to a Cabrillo contest mode.
pub fn contest_mode(rig_mode: &str) -> Option<&'static str> {
    let m = rig_mode.trim().to_ascii_uppercase();
    if m.starts_with("CW") {
        Some("CW")
    } else if m.starts_with("RTTY") || m == "FSK" || m == "FSK-R" {
        Some("RY")
    } else if ["USB", "LSB", "AM", "FM", "WFM", "FMN", "NFM", "SAM", "DSB", "SSB"]
        .iter()
        .any(|x| m == *x || m.starts_with(&format!("{x}-")))
    {
        if m.contains("-D") { Some("DG") } else { Some("PH") }
    } else if ["D-STAR", "DSTAR", "DV", "FDV", "FREEDV"].contains(&m.as_str()) {
        // Digital voice is a phone mode for contest purposes.
        Some("PH")
    } else if m.starts_with("PKT") || m.starts_with("DATA") || m.starts_with("DIG") || m.starts_with("PSK") {
        Some("DG")
    } else {
        None
    }
}

enum Client {
    Hamlib(hamlib::Client),
    Rigctld(rigctld::Client),
    Flrig(flrig::Client),
    Tci(Box<tci::Client>),
    Flex(Box<flex::Client>),
}

impl Client {
    async fn connect(cfg: &RigConfig, app: &AppHandle, process: &hamlib::Process) -> Result<Self, String> {
        match cfg.kind {
            RigKind::Hamlib => {
                let resources = app.path().resource_dir().ok();
                hamlib::Client::start(cfg, resources.as_deref(), process.clone())
                    .await
                    .map(Client::Hamlib)
            }
            RigKind::Rigctld => rigctld::Client::connect(&cfg.host, cfg.port)
                .await
                .map(Client::Rigctld),
            RigKind::Flrig => flrig::Client::connect(&cfg.host, cfg.port)
                .await
                .map(Client::Flrig),
            RigKind::Tci => tci::Client::connect(&cfg.host, cfg.port)
                .await
                .map(|c| Client::Tci(Box::new(c))),
            RigKind::Flex => flex::Client::connect(&cfg.host, cfg.port)
                .await
                .map(|c| Client::Flex(Box::new(c))),
            RigKind::None => Err("No rig configured".into()),
        }
    }

    /// The radio's frequency and mode, at most `interval` after the last call.
    /// The radio's frequency and mode, or None when it's connected but has none
    /// to report (a FlexRadio with no slice open).
    async fn poll(&mut self, interval: Duration) -> Result<Option<(u64, String)>, String> {
        match self {
            Client::Hamlib(c) => {
                tokio::time::sleep(interval).await;
                c.poll().await.map(Some)
            }
            Client::Rigctld(c) => {
                tokio::time::sleep(interval).await;
                c.poll().await.map(Some)
            }
            Client::Flrig(c) => {
                tokio::time::sleep(interval).await;
                c.poll().await.map(Some)
            }
            Client::Tci(c) => c.poll(interval).await.map(Some),
            Client::Flex(c) => c.poll(interval).await,
        }
    }

    /// Send a raw command to the radio's control server; only TCI and FlexRadio accept any.
    async fn send(&mut self, text: &str) -> Result<(), String> {
        match self {
            Client::Tci(c) => c.send(text).await,
            Client::Flex(c) => c.send(text).await,
            _ => Ok(()),
        }
    }

    /// Whether the radio pushes changes (TCI, FlexRadio) rather than being polled.
    fn pushes(&self) -> bool {
        matches!(self, Client::Tci(_) | Client::Flex(_))
    }

    async fn run(&mut self, cmd: Command) -> Result<(), String> {
        match cmd {
            Command::Raw(text) => self.send(&text).await,
        }
    }
}

/// Something for the radio connection to do between polls.
enum Command {
    /// Text for the radio's control server (TCI and FlexRadio spots).
    Raw(String),
}

#[derive(Default)]
pub struct Rig {
    task: Mutex<Option<JoinHandle<()>>>,
    status: Arc<Mutex<RigStatus>>,
    /// Commands queued for the radio's control server (TCI and FlexRadio spots).
    outbox: Mutex<Option<mpsc::UnboundedSender<Command>>>,
    /// The rigctld started for the current connection, if any.
    rigctld: Mutex<hamlib::Process>,
    /// How the radio is connected.
    kind: Mutex<RigKind>,
    /// The transverter in use, and a wake-up for the poll loop when it changes.
    selection: Arc<Mutex<Selection>>,
    reselect: Arc<Notify>,
    /// The band switch reader for the current connection, if any.
    switch: Mutex<Option<numato::Reader>>,
}

fn publish(app: &AppHandle, shared: &Mutex<RigStatus>, status: RigStatus) {
    {
        let mut cur = shared.lock().unwrap();
        if *cur == status {
            return;
        }
        *cur = status.clone();
    }
    // Emit after the lock is released. The window asks for this status on the
    // UI thread; holding the lock across the emit deadlocks that thread and
    // the clock and buttons stop.
    let _ = app.emit(STATUS_EVENT, status);
}

async fn run(
    app: AppHandle,
    cfg: RigConfig,
    shared: Arc<Mutex<RigStatus>>,
    mut outbox: mpsc::UnboundedReceiver<Command>,
    process: hamlib::Process,
    selection: Arc<Mutex<Selection>>,
    reselect: Arc<Notify>,
) {
    let poll = Duration::from_millis(cfg.poll_ms.clamp(100, 5000));
    let show = |reading: &Option<(u64, String)>| {
        let sel = selection.lock().unwrap().clone();
        let status = match reading {
            Some((hz, rig_mode)) => tuned(&cfg, &sel, *hz, rig_mode.clone()),
            None => RigStatus {
                connected: true,
                ..sel.status(&cfg)
            },
        };
        publish(&app, &shared, status);
    };
    loop {
        let error = match Client::connect(&cfg, &app, &process).await {
            Ok(mut client) => {
                let mut last: Option<(u64, String)> = None;
                loop {
                    let first = !shared.lock().unwrap().connected;
                    let wait = if first { Duration::ZERO } else { poll };
                    // Commands (PTT especially) go out as soon as they arrive, not
                    // at the next poll, and a new transverter shows at once.
                    // Radios that push changes are waited on directly; polled
                    // ones only during the pause between polls, so a question
                    // and its answer are never cut apart.
                    let polled = if client.pushes() {
                        tokio::select! {
                            Some(cmd) = outbox.recv() => Err(Some(cmd)),
                            _ = reselect.notified() => Err(None),
                            result = client.poll(wait) => Ok(result),
                        }
                    } else {
                        tokio::select! {
                            Some(cmd) = outbox.recv() => Err(Some(cmd)),
                            _ = reselect.notified() => Err(None),
                            _ = tokio::time::sleep(wait) => Ok(client.poll(Duration::ZERO).await),
                        }
                    };
                    let polled = match polled {
                        Ok(result) => result,
                        Err(None) => {
                            show(&last);
                            continue;
                        }
                        Err(Some(cmd)) => match client.run(cmd).await {
                            Ok(()) => continue,
                            Err(e) => break e,
                        },
                    };
                    match polled {
                        Ok(reading) => {
                            last = reading;
                            show(&last);
                        }
                        Err(e) => break e,
                    }
                }
            }
            Err(e) => e,
        };
        // The band switch still works while the radio is away.
        let retry = tokio::time::Instant::now() + Duration::from_secs(2);
        loop {
            let status = RigStatus {
                error: Some(error.clone()),
                ..selection.lock().unwrap().status(&cfg)
            };
            publish(&app, &shared, status);
            tokio::select! {
                _ = tokio::time::sleep_until(retry) => break,
                _ = reselect.notified() => {}
            }
        }
    }
}

/// No radio, only a band switch: report each position it turns to.
async fn switch_only(app: AppHandle, cfg: RigConfig, shared: Arc<Mutex<RigStatus>>, selection: Arc<Mutex<Selection>>, reselect: Arc<Notify>) {
    loop {
        let status = selection.lock().unwrap().status(&cfg);
        publish(&app, &shared, status);
        reselect.notified().await;
    }
}

impl Rig {
    pub fn start(&self, app: AppHandle, cfg: RigConfig) {
        self.stop(&app);
        *self.kind.lock().unwrap() = cfg.kind;
        let shared = self.status.clone();
        let switch = match &cfg.band_switch {
            BandSwitch::Numato { port, pins, invert } if !port.is_empty() => {
                let selection = Arc::clone(&self.selection);
                let reselect = Arc::clone(&self.reselect);
                let changed = Arc::new(move |reading: numato::Reading| {
                    selection.lock().unwrap().switch = reading;
                    reselect.notify_one();
                });
                let poll = Duration::from_millis(200);
                Some(numato::Reader::start(port.clone(), *pins, *invert, poll, changed))
            }
            _ => None,
        };
        let has_switch = switch.is_some();
        *self.switch.lock().unwrap() = switch;
        if cfg.kind == RigKind::None {
            if has_switch {
                let task = switch_only(app, cfg, shared, Arc::clone(&self.selection), Arc::clone(&self.reselect));
                *self.task.lock().unwrap() = Some(tauri::async_runtime::spawn(task));
            }
            return;
        }
        let (tx, rx) = mpsc::unbounded_channel();
        *self.outbox.lock().unwrap() = Some(tx);
        let process = hamlib::Process::default();
        *self.rigctld.lock().unwrap() = process.clone();
        let handle = tauri::async_runtime::spawn(run(
            app,
            cfg,
            shared,
            rx,
            process,
            Arc::clone(&self.selection),
            Arc::clone(&self.reselect),
        ));
        *self.task.lock().unwrap() = Some(handle);
    }

    /// The band picked on the entry line. With a manual band switch, a band
    /// that has a transverter puts it in use; any other band takes it out.
    pub fn select(&self, band: Option<String>) {
        let band = band.filter(|b| !b.is_empty()).map(|b| bands::canonical(&b));
        let mut sel = self.selection.lock().unwrap();
        if sel.manual != band {
            sel.manual = band;
            drop(sel);
            self.reselect.notify_one();
        }
    }

    /// Queue a command for the radio's control server; dropped if none is running.
    pub fn send(&self, cmd: String) {
        if let Some(tx) = self.outbox.lock().unwrap().as_ref() {
            let _ = tx.send(Command::Raw(cmd));
        }
    }

    pub fn stop(&self, app: &AppHandle) {
        if let Some(h) = self.task.lock().unwrap().take() {
            h.abort();
        }
        *self.outbox.lock().unwrap() = None;
        self.shutdown();
        self.switch.lock().unwrap().take();
        self.selection.lock().unwrap().switch = numato::Reading::default();
        publish(app, &self.status, RigStatus::default());
    }

    /// Stop any rigctld we started; called when the app exits.
    pub fn shutdown(&self) {
        self.rigctld.lock().unwrap().kill();
    }

    pub fn status(&self) -> RigStatus {
        self.status.lock().unwrap().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn microwave() -> RigConfig {
        RigConfig {
            transverters: vec![
                Transverter { band: "3cm".into(), offset_mhz: 10_224.0, code: Some(4) },
                Transverter { band: "2.3G".into(), offset_mhz: 2_258.0, code: Some(1) },
                Transverter { band: "47G".into(), offset_mhz: -100.0, code: None },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn a_transverter_moves_the_if_to_the_band() {
        let cfg = microwave();
        let (rf, t) = apply_transverter(144_100_000, Some("10G"), &cfg);
        assert_eq!(rf, 10_368_100_000);
        assert_eq!(t.unwrap().band, "3cm");
        // 23 cm straight from the radio is outside the IF range.
        assert_eq!(apply_transverter(1_296_200_000, Some("10G"), &cfg), (1_296_200_000, None));
        assert_eq!(apply_transverter(144_100_000, None, &cfg).0, 144_100_000);
        assert_eq!(apply_transverter(144_100_000, Some("70cm"), &cfg).0, 144_100_000);
        assert_eq!(apply_transverter(147_000_000, Some("47G"), &cfg).0, 47_000_000);
        assert_eq!(cfg.radio_hz("10G", 10_368_100_000), 144_100_000);
        assert_eq!(cfg.radio_hz("2m", 144_100_000), 144_100_000);
    }

    #[test]
    fn the_switch_position_picks_the_transverter() {
        let mut cfg = microwave();
        cfg.band_switch = BandSwitch::Numato { port: "x".into(), pins: 4, invert: false };
        let mut sel = Selection { manual: Some("10G".into()), ..Default::default() };
        assert_eq!(sel.active(&cfg), None);
        sel.switch.code = Some(1);
        let status = tuned(&cfg, &sel, 145_000_000, "USB".into());
        assert_eq!(status.band.as_deref(), Some("2.3G"));
        assert_eq!(status.freq_hz, Some(2_403_000_000));
        assert_eq!(status.if_hz, Some(145_000_000));
        // With no radio, the switch still names its band.
        assert_eq!(sel.status(&cfg).switch_band.as_deref(), Some("2.3G"));
        sel.switch.code = Some(4);
        assert_eq!(sel.status(&cfg).switch_band.as_deref(), Some("10G"));
        sel.switch.code = Some(9);
        assert_eq!(sel.status(&cfg).switch_band, None);
        assert_eq!(tuned(&cfg, &sel, 145_000_000, "USB".into()).band.as_deref(), Some("2m"));
        cfg.band_switch = BandSwitch::Manual;
        assert_eq!(tuned(&cfg, &sel, 144_100_000, "CW".into()).band.as_deref(), Some("10G"));
    }

    #[test]
    fn modes() {
        assert_eq!(contest_mode("USB"), Some("PH"));
        assert_eq!(contest_mode("FM"), Some("PH"));
        assert_eq!(contest_mode("CWR"), Some("CW"));
        assert_eq!(contest_mode("RTTY"), Some("RY"));
        assert_eq!(contest_mode("PKTUSB"), Some("DG"));
        assert_eq!(contest_mode("USB-D"), Some("DG"));
        assert_eq!(contest_mode("D-STAR"), Some("PH"));
        assert_eq!(contest_mode("DIGU"), Some("DG"));
        assert_eq!(contest_mode("FDV"), Some("PH"));
        assert_eq!(contest_mode("???"), None);
    }
}
