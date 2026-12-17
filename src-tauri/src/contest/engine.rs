use super::def::{
    BestBlocks, Bonus, ContestDef, Dim, ExchField, Formula, MultKind, Points, ReworkKind, norm_code,
};
use crate::model::{LogSetup, Qso};
use crate::{callsign, geo};
use chrono::{DateTime, Duration, NaiveTime, Utc};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Default, Serialize)]
// Defaults are left out when sent to the UI, which fills them back in: most
// contacts in a long general log have nothing but defaults here.
pub struct QsoResult {
    #[serde(skip_serializing_if = "is_false")]
    pub dupe: bool,
    /// Why the contact can't count at all (wrong band, unworkable station...).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invalid: Option<String>,
    /// Problems with the exchange; the contact still counts as worked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub points: f64,
    #[serde(skip_serializing_if = "is_false")]
    pub new_mult: bool,
    /// The multiplier this contact counts towards (prefix or branch), if any.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mult: String,
    #[serde(skip_serializing)]
    pub block: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance_km: Option<f64>,
    /// For dupes, when this station can next be worked on this band and mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_ok: Option<DateTime<Utc>>,
    /// For the latest counted contact with a station on a band and mode, when
    /// it can be worked again there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rework_at: Option<DateTime<Utc>>,
}

pub fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct GroupScore {
    pub name: String,
    pub qsos: u32,
    pub points: f64,
    pub mults: u32,
    pub score: f64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Score {
    pub groups: Vec<GroupScore>,
    pub total: f64,
    pub qsos: u32,
    pub dupes: u32,
    pub invalid: u32,
    pub by_band: Vec<(String, u32)>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Evaluation {
    /// Same order as the QSOs passed to `evaluate`.
    pub results: Vec<QsoResult>,
    pub score: Score,
}

#[derive(Default)]
struct Tally {
    qsos: u32,
    points: f64,
    mults: HashSet<String>,
    blocks: BTreeMap<i64, (f64, HashSet<String>)>,
}

fn group_of(def: &ContestDef, band: &str) -> usize {
    def.score_groups
        .iter()
        .position(|g| g.bands.iter().any(|b| b == band))
        .unwrap_or(0)
}

fn station_invalid(def: &ContestDef, q: &Qso) -> Option<String> {
    if !callsign::is_plausible(&q.call) {
        return Some("Not a valid callsign".into());
    }
    if !def.bands.iter().any(|b| b == &q.band) {
        return Some(format!("{} is not a contest band", q.band));
    }
    if !def.modes.iter().any(|m| m == &q.mode) {
        return Some(format!("{} is not a contest mode", q.mode));
    }
    if !callsign::matches_any(&q.call, &def.workable) {
        return Some("Station is not workable in this contest".into());
    }
    None
}

fn exchange_warning(def: &ContestDef, setup: &LogSetup, q: &Qso) -> Option<String> {
    let mut problems = Vec::new();
    let numeric = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    if def.has_field(ExchField::Serial) && !numeric(&q.rcvd_nr) {
        problems.push("received serial number missing".to_string());
    }
    if def.has_field(ExchField::Number) && callsign::matches_any(&q.call, &def.number_from) {
        let missing = format!("received {} missing", def.number_label.to_lowercase());
        match &def.number_list {
            // Listed codes can have letters (e.g. shire "BU4"); check them against the list.
            Some(list) => {
                let code = norm_code(&q.rcvd_exch);
                if code.is_empty() {
                    problems.push(missing);
                } else if def.number_valid(&code) == Some(false) {
                    let zones = if list.cq_zones { " or a CQ zone" } else { "" };
                    problems.push(format!("{code} is not a listed {}{zones}", list.item));
                }
            }
            None if !numeric(&q.rcvd_exch) => problems.push(missing),
            None => {}
        }
    }
    if def.has_field(ExchField::Locator) && !def.generic {
        if q.rcvd_locator.len() < 6 || !geo::is_valid(&q.rcvd_locator) {
            problems.push("received locator must be at least 6 characters".to_string());
        }
        if q.sent_locator.len() < 6 || !geo::is_valid(&q.sent_locator) {
            problems.push("own locator must be at least 6 characters".to_string());
        }
    }
    if !def.in_session(setup.start, q.time) {
        problems.push("outside the contest operating periods".to_string());
    }
    (!problems.is_empty()).then(|| {
        let mut s = problems.join(", ");
        s[..1].make_ascii_uppercase();
        s
    })
}

fn local_time_factor(setup: &LogSetup, t: DateTime<Utc>, from: &str, to: &str, factor: f64) -> f64 {
    let parse = |s: &str| NaiveTime::parse_from_str(s, "%H:%M").ok();
    let (Some(from), Some(to)) = (parse(from), parse(to)) else {
        return 1.0;
    };
    let local = (t + Duration::minutes(setup.utc_offset_minutes as i64)).time();
    let inside = if from <= to {
        local >= from && local < to
    } else {
        local >= from || local < to
    };
    if inside { factor } else { 1.0 }
}

fn category_is(def: &ContestDef, setup: &LogSetup, b: &Bonus) -> bool {
    let chosen = setup.categories.get(&b.category).cloned().or_else(|| {
        def.categories
            .iter()
            .find(|c| c.key == b.category)
            .map(|c| c.default.clone())
    });
    chosen.as_deref() == Some(b.value.as_str())
}

/// A bonus that applies to this log; `bands` lists where, for per-band bonuses.
pub struct AppliedBonus<'a> {
    pub bonus: &'a Bonus,
    pub bands: Option<Vec<String>>,
}

/// Bonuses that apply to this log, from its setup categories (or their defaults) and,
/// for per-band bonuses, the bands ticked in the setup.
pub fn applied_bonuses<'a>(def: &'a ContestDef, setup: &LogSetup) -> Vec<AppliedBonus<'a>> {
    def.scoring
        .bonus
        .iter()
        .filter_map(|b| {
            if !b.per_band {
                return category_is(def, setup, b).then_some(AppliedBonus {
                    bonus: b,
                    bands: None,
                });
            }
            let bands: Vec<String> = match setup.bonus_bands.get(&b.category) {
                Some(ticked) => def
                    .bands
                    .iter()
                    .filter(|x| ticked.contains(x))
                    .cloned()
                    .collect(),
                // Logs from before per-band bonuses claimed them on every band.
                None if category_is(def, setup, b) => def.bands.clone(),
                None => Vec::new(),
            };
            (!bands.is_empty()).then_some(AppliedBonus {
                bonus: b,
                bands: Some(bands),
            })
        })
        .collect()
}

fn bonus_factor(bonuses: &[AppliedBonus], band: &str) -> f64 {
    bonuses
        .iter()
        .filter(|a| {
            a.bands
                .as_ref()
                .is_none_or(|bands| bands.iter().any(|b| b == band))
        })
        .map(|a| a.bonus.factor)
        .product()
}

/// Points for a valid, non-dupe contact, plus distance for distance-scored contests.
fn points(
    def: &ContestDef,
    setup: &LogSetup,
    bonuses: &[AppliedBonus],
    q: &Qso,
) -> (f64, Option<f64>) {
    let (p, dist) = basic_points(def, setup, q);
    (
        def.scoring.round.apply(p * bonus_factor(bonuses, &q.band)),
        dist,
    )
}

fn basic_points(def: &ContestDef, setup: &LogSetup, q: &Qso) -> (f64, Option<f64>) {
    match &def.scoring.points {
        Points::Fixed {
            base,
            band,
            mode_points,
            foreign,
            mode,
            local_time,
        } => {
            let by_mode = mode_points
                .get(&q.mode)
                .or_else(|| mode_points.get(&def.mode_group(&q.mode)));
            let mut p = band.get(&q.band).or(by_mode).copied().unwrap_or(*base);
            if let Some(f) = foreign
                && callsign::matches_any(&setup.station.callsign, &f.home)
                    != callsign::matches_any(&q.call, &f.home)
            {
                p = f.points;
            }
            p *= mode
                .get(&q.mode)
                .or_else(|| mode.get(&def.mode_group(&q.mode)))
                .copied()
                .unwrap_or(1.0);
            if let Some(lt) = local_time {
                p *= local_time_factor(setup, q.time, &lt.from, &lt.to, lt.factor);
            }
            (p, None)
        }
        Points::Distance {
            band_factor,
            band_table,
            mode,
            taper_km,
            taper_divisor,
            taper_bands,
            max_locator_chars,
            step_km,
        } => {
            if q.rcvd_locator.len() < 6 || q.sent_locator.len() < 6 {
                return (0.0, None);
            }
            let Some(d) =
                geo::distance_km_limited(&q.sent_locator, &q.rcvd_locator, *max_locator_chars)
            else {
                return (0.0, None);
            };
            let basic = if let Some(rows) = band_table.get(&q.band) {
                rows.iter()
                    .find(|(upto, _)| d < *upto)
                    .or(rows.last())
                    .map_or(0.0, |(_, p)| *p)
            } else if let Some(step) = step_km.as_ref().copied().filter(|s| *s > 0.0) {
                // Nearest metre, so a distance that lands on a step is not left just under it.
                let km = (d * 1_000.0).round() / 1_000.0;
                let steps = (km / step).floor() + 1.0;
                steps * band_factor.get(&q.band).copied().unwrap_or(0.0)
            } else {
                let mut km = d;
                if let Some(t) = taper_km
                    && taper_bands.iter().any(|b| b == &q.band)
                    && km > *t
                {
                    km = t + (km - t) / taper_divisor;
                }
                km * band_factor.get(&q.band).copied().unwrap_or(0.0)
            };
            let basic = def.scoring.round.apply(basic);
            let mode_factor = mode
                .get(&q.mode)
                .or_else(|| mode.get(&def.mode_group(&q.mode)))
                .copied()
                .unwrap_or(1.0);
            (basic * mode_factor, Some(d))
        }
        Points::None => (0.0, None),
    }
}

/// When this contact can be worked again: the next period, or later if the
/// five-minute gap across the hour has not elapsed yet.
fn again_at(
    def: &ContestDef,
    start: DateTime<Utc>,
    block: i64,
    contact: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    let period = def.block_start(start, block + 1);
    if def.rework.bridge_minutes <= 0 {
        return period;
    }
    let bridge = contact + Duration::minutes(def.rework.bridge_minutes);
    Some(period.filter(|t| *t >= bridge).unwrap_or(bridge))
}

fn dupe_key(def: &ContestDef, setup: &LogSetup, q: &Qso, block: i64) -> String {
    let mut key = callsign::normalize(&q.call);
    for dim in &def.rework.per {
        key.push('|');
        match dim {
            Dim::Band => key.push_str(&q.band),
            Dim::Mode => key.push_str(&def.mode_group(&q.mode)),
            Dim::Block => key.push_str(&block.to_string()),
        }
    }
    if def.rework.kind == ReworkKind::Block && !def.rework.per.contains(&Dim::Block) {
        key.push_str(&format!("|b{block}"));
    }
    if def.rework.new_square_resets {
        key.push_str(&format!(
            "|{}|{}",
            geo::square(&q.sent_locator),
            geo::square(&q.rcvd_locator)
        ));
    }
    // A rover in a new area is a new contact: the other station may be one, and
    // so may this log.
    if def.rover.is_some() {
        key.push_str(&format!("|{}", norm_number(&q.rcvd_exch)));
        if def.is_rover(setup) {
            key.push_str(&format!("|{}", norm_number(&q.sent_exch)));
        }
    }
    key
}

/// "007" -> "7", "00" -> "0", "bu4" -> "BU4", so numbers and codes compare
/// however they were typed.
fn norm_number(s: &str) -> String {
    let s = norm_code(s);
    let t = s.trim_start_matches('0');
    if t.is_empty() && !s.is_empty() {
        "0".into()
    } else {
        t.to_string()
    }
}

/// The multiplier a contact counts towards, before splitting by band/mode/block.
fn mult_value(def: &ContestDef, setup: &LogSetup, q: &Qso, prefix: &str) -> Option<String> {
    let m = def.multiplier.as_ref()?;
    if !callsign::matches_any(&q.call, &m.only) {
        return None;
    }
    let value = match m.kind {
        MultKind::Prefix => prefix.to_string(),
        MultKind::Number => {
            let n = norm_number(&q.rcvd_exch);
            let well_formed = match def.number_list {
                // Codes not on the list don't count; with no list loaded, take any code.
                Some(_) => {
                    n.chars().all(|c| c.is_ascii_alphanumeric())
                        && def.number_valid(&n) != Some(false)
                }
                None => n.chars().all(|c| c.is_ascii_digit()),
            };
            if n.is_empty() || !well_formed {
                return None;
            }
            if m.not_own && n == norm_number(&setup.sent_number) {
                return None;
            }
            n
        }
    };
    let excluded = m.exclude.iter().any(|x| match m.kind {
        MultKind::Prefix => x.eq_ignore_ascii_case(&value),
        MultKind::Number => norm_number(x) == value,
    });
    (!excluded).then_some(value)
}

fn mult_key(
    def: &ContestDef,
    setup: &LogSetup,
    q: &Qso,
    value: &str,
    block: i64,
) -> Option<String> {
    let m = def.multiplier.as_ref()?;
    let mut key = value.to_string();
    for dim in &m.per {
        key.push('|');
        match dim {
            Dim::Band => key.push_str(&q.band),
            Dim::Mode => key.push_str(&def.mode_group(&q.mode)),
            Dim::Block => key.push_str(&block.to_string()),
        }
    }
    // A rover counts each multiplier again from each area it operates in.
    if def.is_rover(setup) {
        key.push_str(&format!("|from {}", norm_number(&q.sent_exch)));
    }
    Some(key)
}

pub fn evaluate(def: &ContestDef, setup: &LogSetup, qsos: &[Qso]) -> Evaluation {
    if def.general {
        return evaluate_general(qsos);
    }
    let mut order: Vec<usize> = (0..qsos.len()).collect();
    order.sort_by_key(|&i| (qsos[i].time, qsos[i].id));

    let groups = def.score_groups.len().max(1);
    let mut tallies: Vec<Tally> = (0..groups).map(|_| Tally::default()).collect();
    let mut last_worked: HashMap<String, DateTime<Utc>> = HashMap::new();
    // The latest counted contact on each band: call, time and result index.
    // A repeat across a period change needs a gap, unless someone else was worked in between.
    let mut last_on_band: HashMap<String, (String, DateTime<Utc>, usize)> = HashMap::new();
    // The result index of the contact each `last_worked` entry came from.
    let mut last_index: HashMap<String, usize> = HashMap::new();
    let mut results = vec![QsoResult::default(); qsos.len()];
    let mut dupes = 0;
    let mut invalid_count = 0;
    let mut by_band: BTreeMap<String, u32> = BTreeMap::new();
    let bonuses = applied_bonuses(def, setup);
    let rover_wait = def
        .rover
        .as_ref()
        .filter(|_| def.is_rover(setup))
        .map(|r| r.move_minutes);
    // The rover's last contact: when, and from which area.
    let mut last_from: Option<(DateTime<Utc>, String)> = None;

    for i in order {
        let q = &qsos[i];
        let block = def.block_of(setup.start, q.time);
        let prefix = callsign::wpx_prefix(&q.call);
        let mut r = QsoResult {
            block,
            ..Default::default()
        };

        if let Some(reason) = station_invalid(def, q) {
            r.invalid = Some(reason);
            invalid_count += 1;
            results[i] = r;
            continue;
        }
        r.warning = exchange_warning(def, setup, q);
        if let Some(wait) = rover_wait {
            let from = norm_number(&q.sent_exch);
            if let Some((t, prev)) = &last_from
                && *prev != from
                && q.time < *t + Duration::minutes(wait)
            {
                let moved = format!("ess than {wait} minutes after the last contact from {prev}");
                r.warning = Some(match r.warning.take() {
                    Some(w) => format!("{w}, l{moved}"),
                    None => format!("L{moved}"),
                });
            }
            last_from = Some((q.time, from));
        }

        if def.rework.kind != ReworkKind::Off {
            let key = dupe_key(def, setup, q, block);
            match def.rework.kind {
                ReworkKind::Never => r.dupe = last_worked.contains_key(&key),
                ReworkKind::Block => {
                    r.dupe = last_worked.contains_key(&key);
                    if r.dupe {
                        // Same period. If this station is still the last one worked on
                        // the band, the five-minute gap can run past the hour.
                        r.next_ok = def.block_start(setup.start, block + 1);
                        if def.rework.bridge_minutes > 0
                            && let Some((prev_call, prev_time, _)) = last_on_band.get(&q.band)
                            && prev_call == &callsign::normalize(&q.call)
                        {
                            r.next_ok = again_at(def, setup.start, block, *prev_time);
                        }
                    } else if def.rework.bridge_minutes > 0
                        && let Some((prev_call, prev_time, _)) = last_on_band.get(&q.band)
                        && prev_call == &callsign::normalize(&q.call)
                        && q.time < *prev_time + Duration::minutes(def.rework.bridge_minutes)
                    {
                        // Consecutive contacts with this station on this band, across
                        // the hour, with nobody else worked on the band in between.
                        r.dupe = true;
                        r.next_ok = Some(*prev_time + Duration::minutes(def.rework.bridge_minutes));
                    }
                }
                ReworkKind::Interval => {
                    if let Some(t) = last_worked.get(&key) {
                        let next = *t + Duration::minutes(def.rework.minutes);
                        if q.time < next {
                            r.dupe = true;
                            r.next_ok = Some(next);
                        }
                    }
                }
                ReworkKind::Off => {}
            }
            if r.dupe {
                dupes += 1;
                results[i] = r;
                continue;
            }
            last_worked.insert(key.clone(), q.time);
            if def.rework.bridge_minutes > 0 {
                let call = callsign::normalize(&q.call);
                // Someone else on this band lifts the five-minute wait for the station before.
                if let Some((prev_call, _, prev_i)) = last_on_band.get(&q.band).cloned()
                    && prev_call != call
                    && results[prev_i].rework_at.is_some()
                {
                    results[prev_i].rework_at =
                        def.block_start(setup.start, results[prev_i].block + 1);
                }
                last_on_band.insert(q.band.clone(), (call, q.time, i));
            }
            // Only the latest contact with this station shows when it can be worked again.
            if let Some(prev) = last_index.insert(key, i) {
                results[prev].rework_at = None;
            }
            r.rework_at = match def.rework.kind {
                ReworkKind::Never | ReworkKind::Off => None,
                ReworkKind::Block => again_at(def, setup.start, block, q.time),
                ReworkKind::Interval => Some(q.time + Duration::minutes(def.rework.minutes)),
            };
        }
        *by_band.entry(q.band.clone()).or_default() += 1;

        let tally = &mut tallies[group_of(def, &q.band)];
        tally.qsos += 1;
        let (p, dist) = points(def, setup, &bonuses, q);
        r.distance_km = dist;
        if callsign::matches_any(&q.call, &def.scoring.count_only) {
            r.points = p;
        }
        tally.points += r.points;
        let block_tally = tally.blocks.entry(block).or_default();
        block_tally.0 += r.points;
        if let Some(value) = mult_value(def, setup, q, &prefix)
            && let Some(mk) = mult_key(def, setup, q, &value, block)
        {
            block_tally.1.insert(mk.clone());
            r.new_mult = tally.mults.insert(mk);
            r.mult = value;
        }
        results[i] = r;
    }

    let mut score = Score {
        dupes,
        invalid: invalid_count,
        by_band: by_band.into_iter().collect(),
        ..Default::default()
    };
    if let Some(bb) = &def.scoring.best_blocks {
        apply_best_blocks(def, setup, bb, qsos, &results, &mut score);
    } else {
        for (gi, t) in tallies.iter().enumerate() {
            let name = def
                .score_groups
                .get(gi)
                .map(|g| g.name.clone())
                .unwrap_or_else(|| "Total".into());
            let value = match def.scoring.formula {
                Formula::SumPoints => t.points,
                Formula::PointsTimesMults => t.points * t.mults.len() as f64,
                Formula::BlockPointsTimesMults => {
                    t.blocks.values().map(|(p, m)| p * m.len() as f64).sum()
                }
            }
            .ceil();
            score.qsos += t.qsos;
            score.total += value;
            score.groups.push(GroupScore {
                name,
                qsos: t.qsos,
                points: t.points,
                mults: t.mults.len() as u32,
                score: value,
            });
        }
    }
    Evaluation { results, score }
}

fn category_value(def: &ContestDef, setup: &LogSetup, key: &str) -> String {
    if key.is_empty() {
        return String::new();
    }
    setup
        .categories
        .get(key)
        .cloned()
        .or_else(|| {
            def.categories
                .iter()
                .find(|c| c.key == key)
                .map(|c| c.default.clone())
        })
        .unwrap_or_default()
}

fn best_count(def: &ContestDef, setup: &LogSetup, bb: &BestBlocks) -> u32 {
    let value = category_value(def, setup, &bb.category);
    bb.counts
        .get(&value)
        .copied()
        .unwrap_or(bb.default_count)
        .max(1)
}

/// `None` means every mode. `Some` is one mode group, such as `"PH"`.
fn best_mode_filter(def: &ContestDef, setup: &LogSetup, bb: &BestBlocks) -> Option<String> {
    if !bb.per_mode || bb.mode_category.is_empty() {
        return None;
    }
    let value = category_value(def, setup, &bb.mode_category);
    if value.is_empty() || value == bb.all_modes || value == "MIXED" || value == "ALL" {
        return None;
    }
    Some(match value.as_str() {
        "SSB" | "PH" | "PHONE" => "PH".into(),
        "CW" => "CW".into(),
        "DIGI" | "DG" | "DIGITAL" => "DG".into(),
        "RY" | "RTTY" => "RY".into(),
        other => other.to_string(),
    })
}

fn mode_label(group: &str) -> String {
    match group {
        "PH" => "Phone".into(),
        "CW" => "CW".into(),
        "DG" => "Digital".into(),
        "RY" => "RTTY".into(),
        other => other.to_string(),
    }
}

/// Blocks that count: the `n` with the most points, earlier blocks winning a tie.
fn top_blocks(blocks: &BTreeMap<i64, f64>, n: u32) -> HashSet<i64> {
    let mut ranked: Vec<(i64, f64)> = blocks.iter().map(|(k, v)| (*k, *v)).collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    ranked
        .into_iter()
        .take(n as usize)
        .map(|(k, _)| k)
        .collect()
}

/// Replace the summed score with the best N blocks. Contact points are unchanged.
fn apply_best_blocks(
    def: &ContestDef,
    setup: &LogSetup,
    bb: &BestBlocks,
    qsos: &[Qso],
    results: &[QsoResult],
    score: &mut Score,
) {
    let n = best_count(def, setup, bb);
    let filter = best_mode_filter(def, setup, bb);
    let mut modes: Vec<String> = Vec::new();
    if let Some(g) = &filter {
        modes.push(g.clone());
    } else if bb.per_mode {
        for m in &def.modes {
            let g = def.mode_group(m);
            if !modes.contains(&g) {
                modes.push(g);
            }
        }
    } else {
        modes.push(String::new());
    }

    struct Bucket {
        blocks: BTreeMap<i64, f64>,
        qsos: BTreeMap<i64, u32>,
    }
    let mut buckets: BTreeMap<String, Bucket> = BTreeMap::new();
    for mode in &modes {
        buckets.insert(
            mode.clone(),
            Bucket {
                blocks: BTreeMap::new(),
                qsos: BTreeMap::new(),
            },
        );
    }
    for (q, r) in qsos.iter().zip(results.iter()) {
        if r.invalid.is_some() || r.dupe {
            continue;
        }
        let group = if bb.per_mode {
            def.mode_group(&q.mode)
        } else {
            String::new()
        };
        if filter.as_ref().is_some_and(|f| f != &group) {
            continue;
        }
        let Some(bucket) = buckets.get_mut(&group) else {
            continue;
        };
        *bucket.blocks.entry(r.block).or_default() += r.points;
        *bucket.qsos.entry(r.block).or_default() += 1;
    }

    for mode in modes {
        let bucket = buckets.remove(&mode).unwrap_or(Bucket {
            blocks: BTreeMap::new(),
            qsos: BTreeMap::new(),
        });
        let chosen = top_blocks(&bucket.blocks, n);
        let points: f64 = chosen
            .iter()
            .map(|b| bucket.blocks.get(b).copied().unwrap_or(0.0))
            .sum();
        let qsos: u32 = chosen
            .iter()
            .map(|b| bucket.qsos.get(b).copied().unwrap_or(0))
            .sum();
        let value = points.ceil();
        let name = if mode.is_empty() {
            format!("Best {n} days")
        } else {
            format!("{} · best {n} days", mode_label(&mode))
        };
        score.qsos += qsos;
        score.total += value;
        score.groups.push(GroupScore {
            name,
            qsos,
            points,
            mults: 0,
            score: value,
        });
    }
}

/// A general log: every contact counts, with no dupes, points or contest rules.
fn evaluate_general(qsos: &[Qso]) -> Evaluation {
    let mut by_band: BTreeMap<String, u32> = BTreeMap::new();
    let results = qsos
        .iter()
        .map(|q| {
            *by_band.entry(q.band.clone()).or_default() += 1;
            QsoResult::default()
        })
        .collect();
    Evaluation {
        results,
        score: Score {
            qsos: qsos.len() as u32,
            by_band: by_band.into_iter().collect(),
            ..Default::default()
        },
    }
}

/// Evaluate a contact that hasn't been logged yet, as if it were logged now.
pub fn check(def: &ContestDef, setup: &LogSetup, qsos: &[Qso], draft: &Qso) -> QsoResult {
    let mut all: Vec<Qso> = qsos.to_vec();
    all.push(draft.clone());
    evaluate(def, setup, &all).results.pop().unwrap_or_default()
}
