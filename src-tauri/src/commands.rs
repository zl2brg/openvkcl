use crate::cluster::{Cluster, ClusterConfig, ClusterStatus, Spot};
use crate::contest::def::ExchField;
use crate::contest::engine::{self, Evaluation, QsoResult, Score};
use crate::contest::{self, ContestDef};
use crate::dxcc::{self, Country, Cty};
use crate::export::{adif, cabrillo, scoresheet};
use crate::import::{self, ImportSummary};
use crate::model::{LogSetup, Qso, QsoInput};
use crate::multi::{self, Bands, HostOps, Offer};
use crate::qrz::{Qrz, QrzConfig, QrzInfo};
use crate::rig::hamlib::{self, RigModel, SerialPort};
use crate::rig::{Rig, RigConfig, RigKind, RigStatus, flex, tci};
use crate::rotator::{Rotator, RotatorConfig, RotatorStatus};
use crate::scp::{self, Scp, ScpMatches};
use crate::settings::Settings;
use crate::store::Store;
use crate::{callsign, geo, modes, rotator_window, tropo};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State};

pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "_transverter");

type CmdResult<T> = Result<T, String>;

pub struct OpenLog {
    path: PathBuf,
    store: Store,
    setup: LogSetup,
    def: ContestDef,
    qsos: Vec<Qso>,
    /// The log's scoring, kept until the log next changes: worked out once
    /// rather than on every keystroke.
    eval: Option<Evaluation>,
}

impl OpenLog {
    fn new(path: PathBuf, store: Store, setup: LogSetup, def: ContestDef, qsos: Vec<Qso>) -> Self {
        OpenLog {
            path,
            store,
            setup,
            def,
            qsos,
            eval: None,
        }
    }

    fn evaluation(&mut self) -> &Evaluation {
        if self.eval.is_none() {
            self.eval = Some(engine::evaluate(&self.def, &self.setup, &self.qsos));
        }
        self.eval.as_ref().unwrap()
    }

    /// Call after any change to the contacts or setup.
    fn changed(&mut self) {
        self.eval = None;
    }

    /// Store the DXCC number of contacts that don't have one yet (imported
    /// before the country file was there), so their countries aren't looked
    /// up again every time. Returns how many were filled in.
    fn fill_in_countries(&mut self, cty: &Cty) -> Result<usize, String> {
        if !self.def.general || cty.is_empty() {
            return Ok(0);
        }
        let mut numbers = Vec::new();
        for q in self.qsos.iter_mut().filter(|q| q.details.dxcc.is_none()) {
            if let Some(c) = cty.lookup(&q.call) {
                q.details.dxcc = Some(c.dxcc);
                numbers.push((q.id, c.dxcc));
            }
        }
        if !numbers.is_empty() {
            self.store.set_dxcc(&numbers)?;
        }
        Ok(numbers.len())
    }
}

/// What editing or deleting a contact changed: in a general log, just the
/// rows that differ, so a long log isn't sent again.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Changed {
    /// Replace these rows (same id), and remove `removed` if set.
    Rows { rows: Vec<QsoRow>, removed: Option<i64> },
    /// Anything else: the whole log.
    View { view: Box<LogView> },
}

pub struct AppState {
    pub log: Arc<Mutex<Option<OpenLog>>>,
    pub contests: Mutex<Vec<ContestDef>>,
    pub contest_errors: Mutex<Vec<String>>,
    pub contest_dir: PathBuf,
    /// Where lookup files live: MASTER.SCP, cty.csv and contest code lists such as Shire.db3.
    pub config_dir: PathBuf,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub rig: Arc<Rig>,
    pub rotator: Arc<Rotator>,
    pub rotator_place: rotator_window::Placement,
    pub tropo: tropo::Tropo,
    pub scp: Mutex<Scp>,
    pub scp_path: PathBuf,
    pub cty: Arc<Mutex<Cty>>,
    /// Host listener for the open log, or the client link to someone else's.
    pub multi: multi::Share,
    pub cty_path: PathBuf,
    pub qrz: Qrz,
    pub cluster: Cluster,
}

impl AppState {
    /// `config_dir` is shared by every copy (lookups and contest definitions).
    /// `files_dir` belongs to this copy (settings, radio, rotator, and the client queue).
    pub fn new(config_dir: &Path, files_dir: &Path) -> Self {
        let contest_dir = config_dir.join("contests");
        let (defs, errors) = contest::load_with_lists(Some(&contest_dir), Some(config_dir));
        let settings_path = files_dir.join("settings.json");
        let scp_path = config_dir.join("MASTER.SCP");
        let cty_path = config_dir.join("cty.csv");
        AppState {
            log: Arc::new(Mutex::new(None)),
            contests: Mutex::new(defs),
            contest_errors: Mutex::new(errors),
            contest_dir,
            config_dir: config_dir.to_path_buf(),
            settings: Mutex::new(Settings::load(&settings_path)),
            settings_path,
            rig: Arc::new(Rig::default()),
            rotator: Arc::new(Rotator::default()),
            rotator_place: rotator_window::Placement::load(files_dir),
            tropo: tropo::Tropo::default(),
            scp: Mutex::new(Scp::load(&scp_path)),
            scp_path,
            cty: Arc::new(Mutex::new(Cty::load(&cty_path))),
            multi: multi::Share::new(files_dir.join("multi-queue.json")),
            cty_path,
            qrz: Qrz::default(),
            cluster: Cluster::default(),
        }
    }

    fn load_contests(&self) -> (Vec<ContestDef>, Vec<String>) {
        contest::load_with_lists(Some(&self.contest_dir), Some(&self.config_dir))
    }

    fn find_contest(&self, id: &str) -> CmdResult<ContestDef> {
        self.contests
            .lock()
            .unwrap()
            .iter()
            .find(|d| d.id == id)
            .cloned()
            .ok_or_else(|| format!("Unknown contest '{id}'"))
    }

    /// The contest for this log, with a generic contest's own choices applied.
    fn contest_for(&self, setup: &LogSetup) -> CmdResult<ContestDef> {
        Ok(self.find_contest(&setup.contest_id)?.prepare(setup))
    }

    fn remember_log(&self, path: &Path) {
        let mut s = self.settings.lock().unwrap();
        s.last_log = Some(path.display().to_string());
        let _ = s.save(&self.settings_path);
    }
}

#[derive(Serialize)]
pub struct QsoRow {
    #[serde(flatten)]
    qso: Qso,
    #[serde(flatten)]
    result: QsoResult,
    /// In general logs: the station's country, if the country file knows it.
    #[serde(flatten)]
    country: Option<Country>,
    /// In general logs: the first contact with this country.
    #[serde(skip_serializing_if = "engine::is_false")]
    new_dxcc: bool,
}

/// What logging a contact changed: in a general log, usually just the new row
/// at the end, so a long log isn't sent again for every contact.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Logged {
    /// The contact is the newest in the log; add this row to the end.
    Row { row: Box<QsoRow> },
    /// Anything else: the whole log.
    View { view: Box<LogView> },
}

#[derive(Serialize)]
pub struct LogView {
    path: String,
    setup: LogSetup,
    contest: ContestDef,
    qsos: Vec<QsoRow>,
    score: Score,
}

#[derive(Serialize)]
pub struct ContestList {
    contests: Vec<ContestDef>,
    errors: Vec<String>,
    user_dir: String,
}

#[derive(Serialize)]
pub struct ScpStatus {
    /// Calls in MASTER.SCP; 0 when there is none.
    count: usize,
    path: String,
    /// When MASTER.SCP was last downloaded or imported.
    updated: Option<chrono::DateTime<Utc>>,
}

/// A contest's list of exchange codes, e.g. the WIA's Shire.db3.
#[derive(Serialize)]
pub struct CodeListStatus {
    file: String,
    /// What each code is, e.g. "shire".
    item: String,
    url: String,
    /// Codes in the list; 0 when there is none or it can't be read.
    count: usize,
    /// Where the list is, or will be saved.
    path: String,
    updated: Option<DateTime<Utc>>,
    error: Option<String>,
    /// The contests that use it.
    contests: Vec<String>,
}

#[derive(Serialize)]
pub struct CtyStatus {
    /// DXCC entities in the country file; 0 when there is none.
    count: usize,
    path: String,
    updated: Option<DateTime<Utc>>,
}

/// Whether a country has been worked before, on a band or in a mode class.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Need {
    New,
    Worked,
    Confirmed,
}

#[derive(Serialize)]
pub struct DxCheck {
    country: Country,
    /// The country on any band and mode.
    any: Need,
    /// The country on this band.
    band: Need,
    /// The country in this mode class (phone, CW or data).
    mode: Need,
    /// The country on each band and mode class it has been worked on.
    slots: Vec<Slot>,
}

#[derive(Serialize)]
pub struct Slot {
    band: String,
    /// PH, CW or DG.
    class: &'static str,
    need: Need,
}

#[derive(Serialize)]
pub struct ImportResult {
    summary: ImportSummary,
    view: LogView,
}

#[derive(Serialize)]
pub struct CheckResult {
    result: QsoResult,
    /// Sent serial this contact would use.
    sent_nr: String,
    /// Locator last received from this station.
    known_locator: Option<String>,
    /// `number` field (e.g. branch) last received from this station.
    known_exch: Option<String>,
    /// Name last logged for this station, in general logs.
    known_name: Option<String>,
    /// Country and whether it's needed, in general logs.
    dx: Option<DxCheck>,
    previous: Vec<QsoRow>,
}

/// A contact's DXCC number: stored with it, else the country file's answer.
fn dxcc_of(cty: &Cty, q: &Qso) -> Option<u32> {
    q.details.dxcc.or_else(|| cty.lookup(&q.call).map(|c| c.dxcc))
}

/// The contacts that are the first with their country, which show NEW.
fn first_of_country(log: &OpenLog, cty: &Cty) -> std::collections::HashSet<i64> {
    let mut seen = std::collections::HashSet::new();
    log.qsos
        .iter()
        .filter(|q| dxcc_of(cty, q).is_some_and(|d| seen.insert(d)))
        .map(|q| q.id)
        .collect()
}

/// A general log's row for one contact.
fn general_row(cty: &Cty, q: &Qso, new_dxcc: bool) -> QsoRow {
    QsoRow {
        country: country_of(cty, q),
        qso: q.clone(),
        result: QsoResult::default(),
        new_dxcc,
    }
}

/// The country of a contact: the DXCC number it was logged or imported with, else
/// the country file's answer for the call.
fn country_of(cty: &Cty, q: &Qso) -> Option<Country> {
    match q.details.dxcc {
        Some(n) => cty.by_number(n).or_else(|| {
            Some(Country {
                dxcc: n,
                country: format!("DXCC {n}"),
                ..Default::default()
            })
        }),
        None => cty.lookup(&q.call),
    }
}

fn confirmed(q: &Qso) -> bool {
    q.details.qsl_rcvd == "Y" || q.details.lotw_rcvd == "Y"
}

/// Rows for the log, with countries in general logs.
fn rows(log: &OpenLog, cty: &Cty, results: &[QsoResult]) -> Vec<QsoRow> {
    let mut seen = std::collections::HashSet::new();
    log.qsos
        .iter()
        .cloned()
        .zip(results.iter().cloned())
        .map(|(qso, result)| {
            let country = if log.def.general { country_of(cty, &qso) } else { None };
            let new_dxcc = country.as_ref().is_some_and(|c| seen.insert(c.dxcc));
            QsoRow {
                qso,
                result,
                country,
                new_dxcc,
            }
        })
        .collect()
}

fn dx_check(log: &OpenLog, cty: &Cty, draft: &Qso) -> Option<DxCheck> {
    let country = cty.lookup(&draft.call)?;
    let class = modes::class(&draft.mode);
    let (mut any, mut band, mut mode) = (Need::New, Need::New, Need::New);
    let mut slots: std::collections::BTreeMap<(String, &'static str), Need> = Default::default();
    for q in &log.qsos {
        if dxcc_of(cty, q) != Some(country.dxcc) {
            continue;
        }
        let need = if confirmed(q) { Need::Confirmed } else { Need::Worked };
        any = any.max(need);
        if q.band == draft.band {
            band = band.max(need);
        }
        if modes::class(&q.mode) == class {
            mode = mode.max(need);
        }
        let slot = slots.entry((q.band.clone(), modes::class(&q.mode))).or_insert(need);
        *slot = (*slot).max(need);
    }
    Some(DxCheck {
        country,
        any,
        band,
        mode,
        slots: slots
            .into_iter()
            .map(|((band, class), need)| Slot { band, class, need })
            .collect(),
    })
}

fn view(log: &mut OpenLog, cty: &Cty) -> LogView {
    let score = log.evaluation().score.clone();
    let log = &*log;
    let qsos = rows(log, cty, &log.eval.as_ref().unwrap().results);
    LogView {
        path: log.path.display().to_string(),
        setup: log.setup.clone(),
        contest: log.def.clone(),
        qsos,
        score,
    }
}

fn next_sent_nr(log: &OpenLog, band: &str) -> String {
    if log.def.has_field(ExchField::Serial) {
        let per_band = log.setup.serial_per_band || log.def.serial_per_band;
        let max = log
            .qsos
            .iter()
            .filter(|q| !per_band || q.band == band)
            .filter_map(|q| q.sent_nr.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        format!("{:03}", max + 1)
    } else {
        String::new()
    }
}

/// A `number` field as stored: listed codes (e.g. shires) in capitals, anything else
/// just trimmed, since general logs keep free text there.
fn exch_code(def: &ContestDef, s: &str) -> String {
    if def.number_list.is_some() {
        contest::def::norm_code(s)
    } else {
        s.trim().to_string()
    }
}

fn host_operator(log: &OpenLog) -> String {
    log.setup.station.callsign.trim().to_ascii_uppercase()
}

fn draft_qso(log: &OpenLog, input: &QsoInput, operator: &str) -> Qso {
    let rst = |s: &str| {
        if s.trim().is_empty() {
            modes::default_rst(&input.mode).to_string()
        } else {
            s.trim().to_string()
        }
    };
    let sent_locator = if log.def.has_field(ExchField::Locator) {
        geo::normalize_locator(&log.setup.station.locator)
    } else {
        String::new()
    };
    Qso {
        id: -1,
        time: input.time.unwrap_or_else(Utc::now),
        call: callsign::normalize(&input.call),
        band: crate::bands::canonical(&input.band),
        mode: input.mode.clone(),
        freq_khz: input.freq_khz,
        sent_rst: if log.def.has_field(ExchField::Rst) { rst(&input.sent_rst) } else { String::new() },
        sent_nr: next_sent_nr(log, &input.band),
        sent_locator,
        rcvd_rst: if log.def.has_field(ExchField::Rst) { rst(&input.rcvd_rst) } else { String::new() },
        rcvd_nr: input.rcvd_nr.trim().to_string(),
        rcvd_locator: geo::normalize_locator(&input.rcvd_locator),
        operator: operator.trim().to_ascii_uppercase(),
        sent_exch: if log.def.has_field(ExchField::Number) {
            exch_code(&log.def, &log.setup.sent_number)
        } else if log.def.has_field(ExchField::Text) {
            input.sent_exch.trim().to_string()
        } else {
            String::new()
        },
        rcvd_exch: exch_code(&log.def, &input.rcvd_exch),
        details: crate::model::QsoDetails {
            name: input.name.trim().to_string(),
            qth: input.qth.trim().to_string(),
            comment: input.comment.trim().to_string(),
            ..Default::default()
        },
    }
}

fn with_log<T>(state: &AppState, f: impl FnOnce(&mut OpenLog) -> CmdResult<T>) -> CmdResult<T> {
    let mut guard = state.log.lock().unwrap();
    let log = guard.as_mut().ok_or("No log is open")?;
    f(log)
}

#[tauri::command]
pub fn list_contests(state: State<AppState>) -> ContestList {
    let (defs, errors) = state.load_contests();
    *state.contests.lock().unwrap() = defs.clone();
    *state.contest_errors.lock().unwrap() = errors.clone();
    ContestList {
        contests: defs,
        errors,
        user_dir: state.contest_dir.display().to_string(),
    }
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
pub fn save_settings(state: State<AppState>, settings: Settings) -> CmdResult<()> {
    settings.save(&state.settings_path)?;
    *state.settings.lock().unwrap() = settings;
    Ok(())
}

fn begin_sharing(state: &AppState) {
    let log = Arc::clone(&state.log);
    let cty = Arc::clone(&state.cty);
    match state.multi.open_sharing(&move |bands| {
        Arc::new(AppOps { log: Arc::clone(&log), cty: Arc::clone(&cty), bands }) as Arc<dyn HostOps>
    }) {
        Ok(_) => state.multi.announce(),
        Err(e) => state.multi.set_error(e),
    }
}

#[tauri::command]
pub fn new_log(state: State<AppState>, path: String, setup: LogSetup) -> CmdResult<LogView> {
    if state.multi.is_client() {
        return Err("Leave the shared log before opening one on this PC".into());
    }
    let def = state.contest_for(&setup)?;
    let path = PathBuf::from(path);
    let store = Store::create(&path, &setup)?;
    let mut log = OpenLog::new(path.clone(), store, setup, def, Vec::new());
    let v = view(&mut log, &state.cty.lock().unwrap());
    *state.log.lock().unwrap() = Some(log);
    state.remember_log(&path);
    begin_sharing(&state);
    Ok(v)
}

#[tauri::command]
pub fn open_log(state: State<AppState>, path: String) -> CmdResult<LogView> {
    if state.multi.is_client() {
        return Err("Leave the shared log before opening one on this PC".into());
    }
    let path = PathBuf::from(path);
    let (store, setup) = Store::open(&path)?;
    let def = state.contest_for(&setup)?;
    if store.upgraded_from.is_some_and(|v| v < 2)
        && def.has_field(ExchField::Number)
        && !def.has_field(ExchField::Serial)
    {
        store.move_numbers_to_exch()?;
    }
    let qsos = store.qsos()?;
    let mut log = OpenLog::new(path.clone(), store, setup, def, qsos);
    let cty = state.cty.lock().unwrap();
    log.fill_in_countries(&cty)?;
    let v = view(&mut log, &cty);
    drop(cty);
    *state.log.lock().unwrap() = Some(log);
    state.remember_log(&path);
    begin_sharing(&state);
    Ok(v)
}

#[tauri::command]
pub fn close_log(state: State<AppState>) {
    state.multi.stop_host();
    *state.log.lock().unwrap() = None;
}

#[tauri::command]
pub fn get_log(state: State<AppState>) -> Option<LogView> {
    state.log.lock().unwrap().as_mut().map(|l| view(l, &state.cty.lock().unwrap()))
}

#[tauri::command]
pub fn update_setup(state: State<AppState>, setup: LogSetup) -> CmdResult<LogView> {
    if state.multi.is_client() {
        return Err("Setup stays on the host".into());
    }
    let def = state.contest_for(&setup)?;
    let updated = with_log(&state, |log| {
        log.store.save_setup(&setup)?;
        log.setup = setup;
        log.def = def;
        log.changed();
        Ok(view(log, &state.cty.lock().unwrap()))
    })?;
    state.multi.publish();
    Ok(updated)
}

#[tauri::command]
pub fn check_qso(state: State<AppState>, input: QsoInput) -> CmdResult<Value> {
    if state.multi.is_client() {
        return state.multi.submit(multi::Submit::Check(input));
    }
    let result = check_local(&state, input)?;
    to_json(&result)
}

fn check_local(state: &AppState, input: QsoInput) -> CmdResult<CheckResult> {
    let mut guard = state.log.lock().unwrap();
    let log = guard.as_mut().ok_or("No log is open")?;
    let cty = state.cty.lock().unwrap();
    check_open(log, &cty, &input)
}

fn check_open(log: &mut OpenLog, cty: &Cty, input: &QsoInput) -> CmdResult<CheckResult> {
    {
        let mut draft = draft_qso(log, input, "");
        let call = draft.call.clone();
        let known_locator = log
            .qsos
            .iter()
            .rev()
            .find(|q| q.call == call && !q.rcvd_locator.is_empty())
            .map(|q| q.rcvd_locator.clone());
        if draft.rcvd_locator.is_empty()
            && let Some(loc) = &known_locator
        {
            draft.rcvd_locator = loc.clone();
        }
        let known_exch = log
            .qsos
            .iter()
            .rev()
            .find(|q| q.call == call && !q.rcvd_exch.is_empty())
            .map(|q| q.rcvd_exch.clone());
        if draft.rcvd_exch.is_empty()
            && let Some(x) = &known_exch
        {
            draft.rcvd_exch = x.clone();
        }
        let known_name = log
            .qsos
            .iter()
            .rev()
            .find(|q| q.call == call && !q.details.name.is_empty())
            .map(|q| q.details.name.clone());
        let (result, results, dx) = if log.def.general {
            // Nothing to score: skip evaluating what could be a very long log.
            let dx = (!call.is_empty()).then(|| dx_check(log, &cty, &draft)).flatten();
            (QsoResult::default(), vec![QsoResult::default(); log.qsos.len()], dx)
        } else {
            let result = engine::check(&log.def, &log.setup, &log.qsos, &draft);
            // The log's own scoring is kept from the last change.
            (result, log.evaluation().results.clone(), None)
        };
        let previous = log
            .qsos
            .iter()
            .zip(results)
            .filter(|(q, _)| !call.is_empty() && q.call == call)
            .map(|(qso, result)| QsoRow {
                country: log.def.general.then(|| country_of(&cty, qso)).flatten(),
                qso: qso.clone(),
                result,
                new_dxcc: false,
            })
            .collect();
        Ok(CheckResult {
            result,
            sent_nr: draft.sent_nr,
            known_locator,
            known_exch,
            known_name,
            dx,
            previous,
        })
    }
}

fn to_json<T: Serialize>(value: &T) -> CmdResult<Value> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

/// Write one contact and return what the UI should show, plus the stored contact.
fn store_contact(log: &mut OpenLog, cty: &Cty, input: &QsoInput, operator: &str) -> CmdResult<(Logged, Qso)> {
    if !callsign::is_plausible(&input.call) {
        return Err(format!("'{}' is not a valid callsign", input.call.trim()));
    }
    if input.band.is_empty() || input.mode.is_empty() {
        return Err("Choose a band and mode".into());
    }
    for (which, rst) in [("RST sent", &input.sent_rst), ("RST rcvd", &input.rcvd_rst)] {
        if let Some(why) = modes::check_report(&input.mode, rst) {
            return Err(format!("{which} {why}"));
        }
    }
    let mut q = draft_qso(log, input, operator);
    if log.def.general {
        q.details.dxcc = cty.lookup(&q.call).map(|c| c.dxcc);
    }
    q.id = log.store.insert(&q)?;
    let stored = q.clone();
    // A general log's other rows only change if this contact goes before
    // them (a time entered by hand), which can move a country's NEW badge.
    let newest = log.qsos.last().is_none_or(|last| (last.time, last.id) < (q.time, q.id));
    if log.def.general && newest {
        let country = country_of(cty, &q);
        let new_dxcc = country.as_ref().is_some_and(|c| !log.qsos.iter().any(|p| dxcc_of(cty, p) == Some(c.dxcc)));
        log.qsos.push(q.clone());
        log.changed();
        return Ok((
            Logged::Row {
                row: Box::new(QsoRow { qso: q, result: QsoResult::default(), country, new_dxcc }),
            },
            stored,
        ));
    }
    log.qsos.push(q);
    log.qsos.sort_by_key(|q| (q.time, q.id));
    log.changed();
    Ok((Logged::View { view: Box::new(view(log, cty)) }, stored))
}

fn spot_worked(state: &AppState, q: &Qso) {
    let rig = state.settings.lock().unwrap().rig.clone();
    if rig.spots
        && let Some(khz) = q.freq_khz
    {
        let hz = rig.radio_hz(&q.band, (khz * 1000.0).round() as u64);
        let text = format!("worked {} {}", q.band, q.time.format("%H%MZ"));
        let mode = tci::spot_mode(modes::contest(&q.mode), hz);
        match rig.kind {
            RigKind::Tci => state.rig.send(tci::spot(&q.call, mode, hz, &text)),
            RigKind::Flex => state.rig.send(flex::spot(&q.call, &mode.to_ascii_uppercase(), hz, &text)),
            _ => {}
        }
    }
}

#[tauri::command]
pub fn log_qso(state: State<AppState>, input: QsoInput) -> CmdResult<Value> {
    if state.multi.is_client() {
        return state.multi.submit(multi::Submit::Log(input));
    }
    state.multi.claim_host_band(&input.band)?;
    let operator = state.log.lock().unwrap().as_ref().map(host_operator).unwrap_or_default();
    let (logged, qso) = {
        let mut guard = state.log.lock().unwrap();
        let log = guard.as_mut().ok_or("No log is open")?;
        let cty = state.cty.lock().unwrap();
        store_contact(log, &cty, &input, &operator)?
    };
    spot_worked(&state, &qso);
    state.multi.publish();
    to_json(&logged)
}

#[tauri::command]
pub fn update_qso(state: State<AppState>, qso: Qso) -> CmdResult<Value> {
    if state.multi.is_client() {
        return state.multi.submit(multi::Submit::Edit(qso));
    }
    let changed = apply_edit(&state.log, &state.cty, qso, None)?;
    state.multi.publish();
    to_json(&changed)
}

fn apply_edit(logs: &Arc<Mutex<Option<OpenLog>>>, countries: &Arc<Mutex<Cty>>, qso: Qso, remote: Option<&str>) -> CmdResult<Changed> {
    let mut guard = logs.lock().unwrap();
    let log = guard.as_mut().ok_or("No log is open")?;
    {
        let mut qso = qso;
        if let Some(op) = remote {
            qso.operator = op.trim().to_ascii_uppercase();
        }
        qso.call = callsign::normalize(&qso.call);
        qso.rcvd_locator = geo::normalize_locator(&qso.rcvd_locator);
        qso.sent_locator = geo::normalize_locator(&qso.sent_locator);
        qso.rcvd_exch = exch_code(&log.def, &qso.rcvd_exch);
        qso.sent_exch = exch_code(&log.def, &qso.sent_exch);
        let stored = log.qsos.iter().find(|q| q.id == qso.id).ok_or("QSO not found")?;
        // Only reports being changed are checked: imported ones may be anything.
        for (which, new, old) in [
            ("RST sent", &qso.sent_rst, &stored.sent_rst),
            ("RST rcvd", &qso.rcvd_rst, &stored.rcvd_rst),
        ] {
            if new != old
                && let Some(why) = modes::check_report(&qso.mode, new)
            {
                return Err(format!("{which} {why}"));
            }
        }
        let old_call = stored.call.clone();
        // The UI isn't sent these, so keep what's stored.
        qso.details.adif = stored.details.adif.clone();
        qso.details.dxcc = stored.details.dxcc;
        if old_call != qso.call {
            // A new call may be in another country: forget the old one's.
            for k in ["DXCC", "COUNTRY", "CONT", "CQZ", "ITUZ"] {
                qso.details.adif.remove(k);
            }
            qso.details.dxcc = if log.def.general {
                countries.lock().unwrap().lookup(&qso.call).map(|c| c.dxcc)
            } else {
                None
            };
        }
        // A new time can move the contact, so only an edit in place sends just rows.
        let moved = stored.time != qso.time;
        log.store.update(&qso)?;
        let cty = countries.lock().unwrap();
        let before = first_of_country(log, &cty);
        let id = qso.id;
        let slot = log
            .qsos
            .iter_mut()
            .find(|q| q.id == qso.id)
            .ok_or("QSO not found")?;
        *slot = qso;
        log.qsos.sort_by_key(|q| (q.time, q.id));
        log.changed();
        if log.def.general && !moved {
            return Ok(changed_rows(log, &cty, &before, Some(id), None));
        }
        Ok(Changed::View {
            view: Box::new(view(log, &cty)),
        })
    }
}

/// The rows of a general log that an edit or delete changed: `edited`, and any
/// whose NEW badge came or went.
fn changed_rows(
    log: &OpenLog,
    cty: &Cty,
    before: &std::collections::HashSet<i64>,
    edited: Option<i64>,
    removed: Option<i64>,
) -> Changed {
    let after = first_of_country(log, cty);
    let rows = log
        .qsos
        .iter()
        .filter(|q| Some(q.id) == edited || before.contains(&q.id) != after.contains(&q.id))
        .map(|q| general_row(cty, q, after.contains(&q.id)))
        .collect();
    Changed::Rows { rows, removed }
}

fn apply_delete(logs: &Arc<Mutex<Option<OpenLog>>>, countries: &Arc<Mutex<Cty>>, id: i64) -> CmdResult<Changed> {
    let mut guard = logs.lock().unwrap();
    let log = guard.as_mut().ok_or("No log is open")?;
    log.store.delete(id)?;
    let cty = countries.lock().unwrap();
    let before = first_of_country(log, &cty);
    log.qsos.retain(|q| q.id != id);
    log.changed();
    if log.def.general {
        return Ok(changed_rows(log, &cty, &before, None, Some(id)));
    }
    // A contest log is scored again: other contacts' dupes and multipliers can change.
    Ok(Changed::View { view: Box::new(view(log, &cty)) })
}

#[tauri::command]
pub fn delete_qso(state: State<AppState>, id: i64) -> CmdResult<Value> {
    if state.multi.is_client() {
        return state.multi.submit(multi::Submit::Delete(id));
    }
    let changed = apply_delete(&state.log, &state.cty, id)?;
    state.multi.publish();
    to_json(&changed)
}

#[tauri::command]
fn when_of(text: Option<String>) -> CmdResult<Option<DateTime<Utc>>> {
    match text {
        None => Ok(None),
        Some(t) if t.is_empty() => Ok(None),
        Some(t) => DateTime::parse_from_rfc3339(&t).map(|d| Some(d.with_timezone(&Utc))).map_err(|e| e.to_string()),
    }
}

fn export_body(log: &OpenLog, cty: &Cty, kind: &str, from: Option<DateTime<Utc>>, to: Option<DateTime<Utc>>) -> CmdResult<Value> {
    match kind {
        "cabrillo" => {
            if log.def.general {
                return Err("General logs have no contest entry to export".into());
            }
            let eval = engine::evaluate(&log.def, &log.setup, &log.qsos);
            Ok(json!({"text": cabrillo::render(&log.def, &log.setup, &log.qsos, &eval.score, VERSION), "count": log.qsos.len()}))
        }
        "adif" => {
            let qsos: Vec<Qso> = log.qsos.iter().filter(|q| in_range(q.time, from, to)).cloned().collect();
            let count = qsos.len();
            Ok(json!({"text": adif::render(&log.def, &log.setup, &qsos, cty, VERSION), "count": count}))
        }
        "scoresheet" => {
            if log.def.general {
                return Err("General logs have no contest entry to export".into());
            }
            let eval = engine::evaluate(&log.def, &log.setup, &log.qsos);
            Ok(json!({"text": scoresheet::render(&log.def, &log.setup, &log.qsos, &eval), "count": log.qsos.len()}))
        }
        other => Err(format!("Unknown export '{other}'")),
    }
}

fn export_text(body: &Value) -> String {
    body.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string()
}

#[tauri::command]
pub fn cabrillo_text(state: State<AppState>) -> CmdResult<String> {
    if state.multi.is_client() {
        let body = state.multi.submit(multi::Submit::Export { kind: "cabrillo".into(), from: None, to: None })?;
        return Ok(export_text(&body));
    }
    with_log(&state, |log| Ok(export_text(&export_body(log, &state.cty.lock().unwrap(), "cabrillo", None, None)?)))
}

#[tauri::command]
pub fn export_cabrillo(state: State<AppState>, path: String) -> CmdResult<()> {
    let text = cabrillo_text(state)?;
    std::fs::write(&path, text).map_err(|e| format!("{path}: {e}"))
}

fn in_range(t: DateTime<Utc>, from: Option<DateTime<Utc>>, to: Option<DateTime<Utc>>) -> bool {
    from.is_none_or(|f| t >= f) && to.is_none_or(|x| t <= x)
}

/// Export contacts from `from` to `to` (inclusive; either may be open), returning how many.
#[tauri::command]
pub fn export_adif(
    state: State<AppState>,
    path: String,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
) -> CmdResult<usize> {
    let (text, n) = if state.multi.is_client() {
        let body = state.multi.submit(multi::Submit::Export {
            kind: "adif".into(),
            from: from.map(|t| t.to_rfc3339()),
            to: to.map(|t| t.to_rfc3339()),
        })?;
        (export_text(&body), body.get("count").and_then(|n| n.as_u64()).unwrap_or(0) as usize)
    } else {
        with_log(&state, |log| {
            let body = export_body(log, &state.cty.lock().unwrap(), "adif", from, to)?;
            Ok((export_text(&body), body.get("count").and_then(|n| n.as_u64()).unwrap_or(0) as usize))
        })?
    };
    std::fs::write(&path, text).map_err(|e| format!("{path}: {e}"))?;
    Ok(n)
}

/// Add the contacts in an ADIF file to the open log, skipping ones already in it.
#[tauri::command]
pub fn import_adif(
    state: State<AppState>,
    path: String,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
) -> CmdResult<ImportResult> {
    if state.multi.is_client() {
        return Err("Import an ADIF file on the host".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    let records = import::parse(&bytes);
    if records.is_empty() {
        return Err("No contacts found: is this an ADIF (.adi) file?".into());
    }
    let imported = with_log(&state, |log| {
        let (mut qsos, summary) = import::select(&records, &log.def, &log.setup, &log.qsos, from, to);
        if log.def.general {
            let cty = state.cty.lock().unwrap();
            for q in qsos.iter_mut().filter(|q| q.details.dxcc.is_none()) {
                q.details.dxcc = cty.lookup(&q.call).map(|c| c.dxcc);
            }
        }
        log.store.insert_all(&mut qsos)?;
        log.qsos.extend(qsos);
        log.qsos.sort_by_key(|q| (q.time, q.id));
        log.changed();
        Ok(ImportResult {
            summary,
            view: view(log, &state.cty.lock().unwrap()),
        })
    })?;
    state.multi.publish();
    Ok(imported)
}

#[tauri::command]
pub fn export_score_sheet(state: State<AppState>, path: String) -> CmdResult<()> {
    let text = if state.multi.is_client() {
        export_text(&state.multi.submit(multi::Submit::Export { kind: "scoresheet".into(), from: None, to: None })?)
    } else {
        with_log(&state, |log| Ok(export_text(&export_body(log, &state.cty.lock().unwrap(), "scoresheet", None, None)?)))?
    };
    std::fs::write(&path, text).map_err(|e| format!("{path}: {e}"))
}

#[tauri::command]
pub fn rig_connect(app: AppHandle, state: State<AppState>, config: RigConfig) -> CmdResult<()> {
    {
        let mut s = state.settings.lock().unwrap();
        s.rig = config.clone();
        s.save(&state.settings_path)?;
    }
    state.rig.start(app, config);
    Ok(())
}

#[tauri::command]
pub fn rig_disconnect(app: AppHandle, state: State<AppState>) {
    state.rig.stop(&app);
}

#[tauri::command]
pub fn rig_status(state: State<AppState>) -> RigStatus {
    state.rig.status()
}

#[tauri::command]
pub fn rig_select_transverter(state: State<AppState>, band: Option<String>) {
    state.rig.select(band);
}

fn station_locator(state: &AppState) -> String {
    let from_log = state
        .log
        .lock()
        .unwrap()
        .as_ref()
        .map(|l| l.setup.station.locator.clone())
        .unwrap_or_default();
    if geo::is_valid(&from_log) {
        from_log
    } else {
        state.settings.lock().unwrap().station.locator.clone()
    }
}

#[tauri::command]
pub fn rotator_connect(app: AppHandle, state: State<AppState>, config: RotatorConfig) -> CmdResult<()> {
    {
        let mut s = state.settings.lock().unwrap();
        s.rotator = config.clone();
        s.save(&state.settings_path)?;
    }
    state.rotator.start(app, config);
    Ok(())
}

#[tauri::command]
pub fn rotator_disconnect(app: AppHandle, state: State<AppState>) {
    state.rotator.disconnect(&app);
}

#[tauri::command]
pub fn rotator_status(state: State<AppState>) -> RotatorStatus {
    state.rotator.status()
}

#[tauri::command]
pub fn rotator_set_azimuth(state: State<AppState>, azimuth: f64) -> CmdResult<()> {
    if !azimuth.is_finite() {
        return Err("Enter an azimuth from 0 to 360.".into());
    }
    state.rotator.set_azimuth(azimuth)
}

#[tauri::command]
pub fn rotator_point_locator(state: State<AppState>, locator: String) -> CmdResult<f64> {
    let from = station_locator(&state);
    let az = geo::bearing_deg(&from, &locator).ok_or_else(|| {
        if !geo::is_valid(&from) {
            "Set your station locator in Setup.".to_string()
        } else {
            "Enter a locator to point at.".to_string()
        }
    })?;
    state.rotator.set_azimuth(az)?;
    Ok(az)
}

#[tauri::command]
pub fn rotator_stop(state: State<AppState>) -> CmdResult<()> {
    state.rotator.stop_rotor()
}

/// Async so that, on Windows, the new window is not built on the thread that runs it.
#[tauri::command]
pub async fn rotator_window_open(app: AppHandle, focus: bool) -> CmdResult<()> {
    rotator_window::open(&app, focus)
}

#[tauri::command]
pub async fn rotator_window_close(app: AppHandle) {
    rotator_window::close(&app);
}

#[tauri::command]
pub async fn tropo_steps(state: State<'_, AppState>) -> CmdResult<Vec<tropo::Step>> {
    state.tropo.steps().await
}

/// Sent as raw bytes: a grid is about 3 MB, too big to pass as JSON numbers.
#[tauri::command]
pub async fn tropo_grid(state: State<'_, AppState>, file: String) -> CmdResult<tauri::ipc::Response> {
    let grid = state.tropo.grid(&file).await?;
    Ok(tauri::ipc::Response::new(grid.as_ref().clone()))
}

/// Latitude and longitude of a locator's centre, for the rotator map.
#[tauri::command]
pub fn locator_center(locator: String) -> Option<(f64, f64)> {
    geo::center(&locator)
}
#[tauri::command]
pub async fn rig_models(app: AppHandle) -> CmdResult<Vec<RigModel>> {
    hamlib::models(app.path().resource_dir().ok().as_deref()).await
}

/// FlexRadios announcing themselves on the local network.
#[tauri::command]
pub async fn flex_discover() -> CmdResult<Vec<flex::Found>> {
    flex::discover(std::time::Duration::from_secs(3)).await
}

#[tauri::command]
pub async fn serial_ports() -> Vec<SerialPort> {
    hamlib::serial_ports()
}

#[tauri::command]
pub fn app_version() -> &'static str {
    VERSION
}

/// The Hamlib OpenVKCL will run: the bundled copy on Windows, otherwise `rigctld` on PATH.
#[tauri::command]
pub async fn hamlib_version(app: AppHandle) -> Option<String> {
    hamlib::version(app.path().resource_dir().ok().as_deref()).await
}

fn scp_status_of(state: &AppState) -> ScpStatus {
    ScpStatus {
        count: state.scp.lock().unwrap().len(),
        path: state.scp_path.display().to_string(),
        updated: std::fs::metadata(&state.scp_path)
            .and_then(|m| m.modified())
            .ok()
            .map(chrono::DateTime::<Utc>::from),
    }
}

/// Check `text` looks like MASTER.SCP, save it as ours and start using it.
fn install_scp(state: &AppState, text: &str) -> CmdResult<ScpStatus> {
    let db = Scp::parse(text);
    if db.len() < 10 || !db.calls().iter().take(100).all(|c| callsign::is_plausible(c)) {
        return Err("That doesn't look like a MASTER.SCP file (one callsign per line)".into());
    }
    if let Some(dir) = state.scp_path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&state.scp_path, text).map_err(|e| format!("{}: {e}", state.scp_path.display()))?;
    *state.scp.lock().unwrap() = db;
    Ok(scp_status_of(state))
}

#[tauri::command]
pub fn scp_status(state: State<AppState>) -> ScpStatus {
    scp_status_of(&state)
}

#[tauri::command]
pub async fn scp_download(state: State<'_, AppState>) -> CmdResult<ScpStatus> {
    let fail = |e: reqwest::Error| format!("Downloading MASTER.SCP failed: {e}");
    let text = reqwest::Client::new()
        .get(scp::DOWNLOAD_URL)
        .timeout(std::time::Duration::from_secs(60))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(fail)?
        .text()
        .await
        .map_err(fail)?;
    install_scp(&state, &text)
}

#[tauri::command]
pub fn scp_import(state: State<AppState>, path: String) -> CmdResult<ScpStatus> {
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    install_scp(&state, &text)
}

/// Calls from MASTER.SCP and the open log that match what has been typed so far.
#[tauri::command]
pub fn scp_lookup(state: State<AppState>, partial: String) -> ScpMatches {
    let log_calls: Vec<String> = state
        .log
        .lock()
        .unwrap()
        .as_ref()
        .map(|l| l.qsos.iter().map(|q| q.call.clone()).collect())
        .unwrap_or_default();
    let db = state.scp.lock().unwrap();
    let sources = db.calls().iter().chain(log_calls.iter()).map(String::as_str);
    scp::lookup(&partial, sources, 30)
}

fn cty_status_of(state: &AppState) -> CtyStatus {
    CtyStatus {
        count: state.cty.lock().unwrap().len(),
        path: state.cty_path.display().to_string(),
        updated: std::fs::metadata(&state.cty_path)
            .and_then(|m| m.modified())
            .ok()
            .map(DateTime::<Utc>::from),
    }
}

/// Check `text` looks like cty.csv, save it as ours and start using it.
fn install_cty(state: &AppState, text: &str) -> CmdResult<CtyStatus> {
    let cty = Cty::parse(text);
    if cty.len() < 300 {
        return Err("That doesn't look like a cty.csv country file".into());
    }
    if let Some(dir) = state.cty_path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&state.cty_path, text).map_err(|e| format!("{}: {e}", state.cty_path.display()))?;
    *state.cty.lock().unwrap() = cty;
    if let Some(log) = state.log.lock().unwrap().as_mut() {
        log.fill_in_countries(&state.cty.lock().unwrap())?;
    }
    Ok(cty_status_of(state))
}

#[tauri::command]
pub fn cty_status(state: State<AppState>) -> CtyStatus {
    cty_status_of(&state)
}

#[tauri::command]
pub async fn cty_download(state: State<'_, AppState>) -> CmdResult<CtyStatus> {
    let fail = |e: reqwest::Error| format!("Downloading the country file failed: {e}");
    let text = reqwest::Client::new()
        .get(dxcc::DOWNLOAD_URL)
        .timeout(std::time::Duration::from_secs(60))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(fail)?
        .text()
        .await
        .map_err(fail)?;
    install_cty(&state, &text)
}

#[tauri::command]
pub fn cty_import(state: State<AppState>, path: String) -> CmdResult<CtyStatus> {
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    install_cty(&state, &text)
}

pub fn qrz_agent() -> String {
    format!("OpenVKCL/{VERSION}")
}

/// Log in with `config` (which may not be saved yet) to check it works.
#[tauri::command]
pub async fn qrz_test(state: State<'_, AppState>, config: QrzConfig) -> CmdResult<String> {
    state.qrz.test(&config, &qrz_agent()).await
}

#[tauri::command]
pub async fn qrz_lookup(state: State<'_, AppState>, call: String) -> CmdResult<Option<QrzInfo>> {
    let cfg = state.settings.lock().unwrap().qrz.clone();
    if !cfg.enabled || !callsign::is_plausible(&call) {
        return Ok(None);
    }
    state.qrz.lookup(&cfg, &qrz_agent(), &call).await
}

/// The DX cluster login: its own callsign, else the station's.
pub fn cluster_login(settings: &Settings) -> String {
    let own = settings.cluster.callsign.trim();
    if own.is_empty() { settings.station.callsign.clone() } else { own.to_string() }
}

/// Save the DX cluster settings and reconnect with them.
#[tauri::command]
pub fn cluster_connect(app: AppHandle, state: State<AppState>, config: ClusterConfig) -> CmdResult<ClusterStatus> {
    let login = {
        let mut s = state.settings.lock().unwrap();
        s.cluster = config.clone();
        s.save(&state.settings_path)?;
        cluster_login(&s)
    };
    state.cluster.start(app, config, login);
    Ok(state.cluster.status())
}

#[tauri::command]
pub fn cluster_status(state: State<AppState>) -> ClusterStatus {
    state.cluster.status()
}

/// Recent spots, oldest first, for the UI to start from.
#[tauri::command]
pub fn cluster_spots(state: State<AppState>) -> Vec<Spot> {
    state.cluster.spots()
}

fn code_lists_of(state: &AppState) -> Vec<CodeListStatus> {
    let contests = state.contests.lock().unwrap();
    let mut lists: Vec<CodeListStatus> = Vec::new();
    for d in contests.iter() {
        let Some(list) = &d.number_list else { continue };
        if let Some(seen) = lists.iter_mut().find(|l| l.file == list.file) {
            seen.contests.push(d.name.clone());
            continue;
        }
        let path = contest::codes::find(&list.file, &[&state.config_dir, &state.contest_dir])
            .unwrap_or_else(|| state.config_dir.join(&list.file));
        lists.push(CodeListStatus {
            file: list.file.clone(),
            item: list.item.clone(),
            url: list.url.clone(),
            count: d.number_names.len(),
            path: path.display().to_string(),
            updated: std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .ok()
                .map(DateTime::<Utc>::from),
            error: d.number_list_error.clone(),
            contests: vec![d.name.clone()],
        });
    }
    lists
}

/// Check `bytes` are the code list `file`, save it with the other lookup files,
/// and start using it in the contests and the open log.
fn install_code_list(state: &AppState, file: &str, bytes: &[u8]) -> CmdResult<Vec<CodeListStatus>> {
    contest::codes::install(&state.config_dir, file, bytes)?;
    let (defs, errors) = state.load_contests();
    if let Some(log) = state.log.lock().unwrap().as_mut()
        && let Some(fresh) = defs.iter().find(|d| d.id == log.def.id)
    {
        log.def.number_names = fresh.number_names.clone();
        log.def.number_list_error = fresh.number_list_error.clone();
        // Codes now on (or off) the list change what counts as a multiplier.
        log.changed();
    }
    *state.contests.lock().unwrap() = defs;
    *state.contest_errors.lock().unwrap() = errors;
    Ok(code_lists_of(state))
}

/// Contests' code lists, such as the VK Shires list, and whether each is there.
#[tauri::command]
pub fn code_lists(state: State<AppState>) -> Vec<CodeListStatus> {
    code_lists_of(&state)
}

/// Download the code list `file` from where its contest says it's published.
#[tauri::command]
pub async fn code_list_download(state: State<'_, AppState>, file: String) -> CmdResult<Vec<CodeListStatus>> {
    let url = code_lists_of(&state)
        .into_iter()
        .find(|l| l.file == file && !l.url.is_empty())
        .map(|l| l.url)
        .ok_or_else(|| format!("No download address for {file}"))?;
    let fail = |e: reqwest::Error| format!("Downloading {file} failed: {e}");
    let bytes = reqwest::Client::new()
        .get(&url)
        .timeout(std::time::Duration::from_secs(60))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(fail)?
        .bytes()
        .await
        .map_err(fail)?;
    install_code_list(&state, &file, &bytes)
}

/// Use the file at `path` as the code list `file`.
#[tauri::command]
pub fn code_list_import(state: State<AppState>, file: String, path: String) -> CmdResult<Vec<CodeListStatus>> {
    let bytes = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    install_code_list(&state, &file, &bytes)
}

struct AppOps {
    log: Arc<Mutex<Option<OpenLog>>>,
    cty: Arc<Mutex<Cty>>,
    bands: Arc<Mutex<Bands>>,
}

fn reject_other_band(bands: &Bands, client: u32, stored_band: &str, new_band: &str) -> Result<(), String> {
    let own = bands.client_band(client)?;
    if crate::bands::canonical(stored_band) != own || crate::bands::canonical(new_band) != own {
        Err("A station can only change contacts on its own band".into())
    } else {
        Ok(())
    }
}

impl HostOps for AppOps {
    fn offer(&self) -> Offer {
        let (contest, call, bands) = {
            let guard = self.log.lock().unwrap();
            match guard.as_ref() {
                Some(log) => (log.def.name.clone(), host_operator(log), log.def.bands.clone()),
                None => (String::new(), String::new(), Vec::new()),
            }
        };
        Offer { contest, call: call.clone(), bands, stations: self.bands.lock().unwrap().stations(&call) }
    }

    fn view(&self) -> Result<Value, String> {
        let mut guard = self.log.lock().unwrap();
        let log = guard.as_mut().ok_or("No log is open")?;
        to_json(&view(log, &self.cty.lock().unwrap()))
    }

    fn log(&self, operator: &str, input: QsoInput) -> Result<Value, String> {
        let mut guard = self.log.lock().unwrap();
        let log = guard.as_mut().ok_or("No log is open")?;
        let (logged, _) = store_contact(log, &self.cty.lock().unwrap(), &input, operator)?;
        to_json(&logged)
    }

    fn edit(&self, operator: &str, client: u32, qso: Qso) -> Result<Value, String> {
        let stored = {
            let guard = self.log.lock().unwrap();
            let log = guard.as_ref().ok_or("No log is open")?;
            log.qsos.iter().find(|q| q.id == qso.id).map(|q| q.band.clone()).ok_or("QSO not found")?
        };
        reject_other_band(&self.bands.lock().unwrap(), client, &stored, &qso.band)?;
        to_json(&apply_edit(&self.log, &self.cty, qso, Some(operator))?)
    }

    fn delete(&self, _operator: &str, client: u32, id: i64) -> Result<Value, String> {
        let stored = {
            let guard = self.log.lock().unwrap();
            let log = guard.as_ref().ok_or("No log is open")?;
            log.qsos.iter().find(|q| q.id == id).map(|q| q.band.clone()).ok_or("QSO not found")?
        };
        reject_other_band(&self.bands.lock().unwrap(), client, &stored, &stored)?;
        to_json(&apply_delete(&self.log, &self.cty, id)?)
    }

    fn check(&self, input: QsoInput) -> Result<Value, String> {
        let mut guard = self.log.lock().unwrap();
        let log = guard.as_mut().ok_or("No log is open")?;
        to_json(&check_open(log, &self.cty.lock().unwrap(), &input)?)
    }

    fn export(&self, kind: &str, from: Option<String>, to: Option<String>) -> Result<Value, String> {
        let guard = self.log.lock().unwrap();
        let log = guard.as_ref().ok_or("No log is open")?;
        export_body(log, &self.cty.lock().unwrap(), kind, when_of(from)?, when_of(to)?)
    }

    fn label(&self) -> (String, String) {
        let guard = self.log.lock().unwrap();
        match guard.as_ref() {
            Some(log) => (log.def.name.clone(), host_operator(log)),
            None => (String::new(), String::new()),
        }
    }
}

#[tauri::command]
pub fn multi_status(state: State<AppState>) -> multi::MultiStatus {
    state.multi.status()
}

#[tauri::command]
pub fn multi_join(state: State<AppState>, addr: String, operator: String, band: String) -> CmdResult<()> {
    state.multi.join(&addr, &operator, &band)
}

#[tauri::command]
pub fn multi_leave(state: State<AppState>) {
    state.multi.leave();
}

#[tauri::command]
pub fn multi_peek(addr: String) -> CmdResult<Offer> {
    multi::peek(&addr)
}

#[tauri::command]
pub fn multi_discover() -> CmdResult<Vec<multi::Found>> {
    multi::discover(std::time::Duration::from_millis(1200))
}

#[tauri::command]
pub fn multi_claim_band(state: State<AppState>, band: String) -> CmdResult<()> {
    if state.multi.is_client() {
        state.multi.submit(multi::Submit::Band(band))?;
        return Ok(());
    }
    state.multi.claim_host_band(&band)?;
    state.multi.announce();
    Ok(())
}

#[tauri::command]
pub fn multi_discard(state: State<AppState>) {
    state.multi.discard_queue();
}

/// Send sharing events to the window. Called once, while the app is starting.
pub fn watch_sharing(app: &tauri::AppHandle) {
    use tauri::Emitter;
    let handle = app.clone();
    app.state::<AppState>().multi.set_listener(Arc::new(move |event| {
        let handle = handle.clone();
        // Opening the log emits from inside the web view's IPC callback. Calling
        // back into that view before the callback returns deadlocks WebKitGTK:
        // the clock stops and no button runs. Hand the event to the runtime
        // first, the same way radio status does.
        tauri::async_runtime::spawn(async move {
            let _ = match event {
                multi::ShareEvent::View { view, stations } => {
                    handle.emit("multi-view", json!({ "view": view, "stations": stations }))
                }
                multi::ShareEvent::Status(status) => handle.emit("multi-status", status),
                multi::ShareEvent::Stations(stations) => handle.emit("multi-stations", stations),
                multi::ShareEvent::Notice { text, error } => handle.emit("multi-notice", json!({ "text": text, "error": error })),
            };
        });
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Station;
    use chrono::TimeZone;

    const CTY: &str = "JA,Japan,339,AS,25,45,36.40,-138.38,-9.0,JA;\nK,United States,291,NA,5,8,37.60,91.87,5.0,K W;\n";

    fn general_log(calls: &[&str]) -> OpenLog {
        let def = contest::load_all(None).0.into_iter().find(|d| d.general).unwrap();
        let start = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        let setup = LogSetup {
            contest_id: def.id.clone(),
            start,
            station: Station {
                callsign: "VK2YI".into(),
                ..Default::default()
            },
            sent_number: String::new(),
            serial_per_band: false,
            vkcl_space: None,
            utc_offset_minutes: 600,
            location: String::new(),
            categories: Default::default(),
            bonus_bands: Default::default(),
            soapbox: String::new(),
            generic: Default::default(),
        };
        let dir = std::env::temp_dir().join(format!("openvkcl-cmd-{}-{}", std::process::id(), calls.join("")));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("log.ovkcl");
        let mut store = Store::create(&path, &setup).unwrap();
        let mut qsos: Vec<Qso> = calls
            .iter()
            .enumerate()
            .map(|(i, c)| Qso {
                id: 0,
                time: start + chrono::Duration::minutes(i as i64),
                call: (*c).into(),
                band: "20m".into(),
                mode: "SSB".into(),
                freq_khz: None,
                sent_rst: "59".into(),
                sent_nr: String::new(),
                sent_locator: String::new(),
                rcvd_rst: "59".into(),
                rcvd_nr: String::new(),
                rcvd_locator: String::new(),
                operator: String::new(),
                sent_exch: String::new(),
                rcvd_exch: String::new(),
                details: Default::default(),
            })
            .collect();
        store.insert_all(&mut qsos).unwrap();
        OpenLog::new(path, store, setup, def, qsos)
    }

    fn ids(c: &Changed) -> (Vec<(String, bool)>, Option<i64>) {
        match c {
            Changed::Rows { rows, removed } => (
                rows.iter().map(|r| (r.qso.call.clone(), r.new_dxcc)).collect(),
                *removed,
            ),
            Changed::View { .. } => panic!("expected rows"),
        }
    }

    #[test]
    fn countries_are_stored_once() {
        let cty = Cty::parse(CTY);
        let mut log = general_log(&["JA1AA", "W1AW", "ZZ9ZZ"]);
        // ZZ9ZZ is in no country, so it stays unknown.
        assert_eq!(log.fill_in_countries(&cty).unwrap(), 2);
        assert_eq!(log.fill_in_countries(&cty).unwrap(), 0);
        let reopened = log.store.qsos().unwrap();
        let stored: Vec<Option<u32>> = reopened.iter().map(|q| q.details.dxcc).collect();
        assert_eq!(stored, vec![Some(339), Some(291), None]);
    }

    #[test]
    fn deleting_moves_the_new_badge() {
        let cty = Cty::parse(CTY);
        let mut log = general_log(&["JA1AA", "JA2BB", "W1AW"]);
        log.fill_in_countries(&cty).unwrap();
        let before = first_of_country(&log, &cty);
        let first = log.qsos[0].id;
        log.qsos.retain(|q| q.id != first);
        // JA2BB is now the first Japan contact; W1AW is unchanged and not sent.
        let (rows, removed) = ids(&changed_rows(&log, &cty, &before, None, Some(first)));
        assert_eq!(rows, vec![("JA2BB".to_string(), true)]);
        assert_eq!(removed, Some(first));
    }

    #[test]
    fn editing_a_call_sends_the_rows_it_changes() {
        let cty = Cty::parse(CTY);
        let mut log = general_log(&["W1AW", "JA1AA", "W2XX"]);
        log.fill_in_countries(&cty).unwrap();
        let before = first_of_country(&log, &cty);
        // W1AW becomes a Japanese call: it's now the first Japan contact, JA1AA
        // loses its NEW badge and W2XX gains the United States one.
        let id = log.qsos[0].id;
        log.qsos[0].call = "JA9ZZ".into();
        log.qsos[0].details.dxcc = Some(339);
        let (rows, _) = ids(&changed_rows(&log, &cty, &before, Some(id), None));
        assert_eq!(
            rows,
            vec![("JA9ZZ".to_string(), true), ("JA1AA".to_string(), false), ("W2XX".to_string(), true)]
        );
    }

    #[test]
    fn scoring_is_kept_until_the_log_changes() {
        let mut log = general_log(&["JA1AA"]);
        assert_eq!(log.evaluation().score.qsos, 1);
        log.qsos.push(log.qsos[0].clone());
        // Still the kept scoring until told the log changed.
        assert_eq!(log.evaluation().score.qsos, 1);
        log.changed();
        assert_eq!(log.evaluation().score.qsos, 2);
    }

    #[test]
    fn a_client_contact_is_written_into_the_log_file() {
        let dir = std::env::temp_dir().join(format!("openvkcl-share-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let state = AppState::new(&dir, &dir);
        let def = state.contests.lock().unwrap().iter().find(|d| d.id == "general").unwrap().clone();
        let setup = LogSetup {
            contest_id: "general".into(),
            start: Utc::now(),
            station: Station { callsign: "VK3AAA".into(), ..Default::default() },
            sent_number: String::new(),
            serial_per_band: false,
            vkcl_space: None,
            utc_offset_minutes: 600,
            location: String::new(),
            categories: Default::default(),
            bonus_bands: Default::default(),
            soapbox: String::new(),
            generic: Default::default(),
        };
        let path = dir.join("field.ovkcl");
        let prepared = def.prepare(&setup);
        let store = Store::create(&path, &setup).unwrap();
        *state.log.lock().unwrap() = Some(OpenLog::new(path.clone(), store, setup, prepared, Vec::new()));
        begin_sharing(&state);
        let port = state.multi.port().expect("host is listening");
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.set_read_timeout(Some(std::time::Duration::from_secs(3))).unwrap();
        let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        use std::io::{BufRead, Write};
        reader.read_line(&mut line).unwrap();
        writeln!(stream, r#"{{"op":"join","operator":"ZL2BRG","band":"40m"}}"#).unwrap();
        line.clear();
        reader.read_line(&mut line).unwrap();
        assert!(line.contains("joined"), "{line}");
        writeln!(stream, r#"{{"op":"log","tag":"1","input":{{"call":"VK2ABC","band":"40m","mode":"CW"}}}}"#).unwrap();
        // Joining publishes the station list before the contact is acknowledged.
        let mut saw_ok = false;
        for _ in 0..6 {
            line.clear();
            reader.read_line(&mut line).unwrap();
            if line.contains("\"op\":\"ok\"") {
                saw_ok = true;
                break;
            }
            assert!(line.contains("\"op\":\"stations\""), "{line}");
        }
        assert!(saw_ok, "host did not acknowledge the contact");
        drop(stream);
        state.multi.shutdown();
        let (store, _) = Store::open(&path).unwrap();
        let saved = store.qsos().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].call, "VK2ABC");
        assert_eq!(saved[0].operator, "ZL2BRG");
        assert_eq!(saved[0].band, "40m");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
