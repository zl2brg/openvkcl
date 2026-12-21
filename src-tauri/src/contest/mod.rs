pub mod codes;
pub mod def;
pub mod engine;

pub use def::ContestDef;

use std::path::Path;

const BUILTIN: &[(&str, &str)] = &[
    ("general.toml", include_str!("../../contests/general.toml")),
    ("generic.toml", include_str!("../../contests/generic.toml")),
    ("wia-rd.toml", include_str!("../../contests/wia-rd.toml")),
    ("wia-tt.toml", include_str!("../../contests/wia-tt.toml")),
    ("wia-ha.toml", include_str!("../../contests/wia-ha.toml")),
    (
        "wia-jmmfd.toml",
        include_str!("../../contests/wia-jmmfd.toml"),
    ),
    (
        "wia-vhfuhf.toml",
        include_str!("../../contests/wia-vhfuhf.toml"),
    ),
    (
        "wia-rosshull.toml",
        include_str!("../../contests/wia-rosshull.toml"),
    ),
    (
        "wia-vkshires.toml",
        include_str!("../../contests/wia-vkshires.toml"),
    ),
    (
        "nzart-vhf-dx.toml",
        include_str!("../../contests/nzart-vhf-dx.toml"),
    ),
    (
        "nzart-vhf-lowband.toml",
        include_str!("../../contests/nzart-vhf-lowband.toml"),
    ),
    (
        "nzart-vhf-microwave.toml",
        include_str!("../../contests/nzart-vhf-microwave.toml"),
    ),
    (
        "nzart-vhf-fd.toml",
        include_str!("../../contests/nzart-vhf-fd.toml"),
    ),
    (
        "nzart-jwmfd.toml",
        include_str!("../../contests/nzart-jwmfd.toml"),
    ),
    (
        "nzart-memorial.toml",
        include_str!("../../contests/nzart-memorial.toml"),
    ),
    (
        "nzart-sangster.toml",
        include_str!("../../contests/nzart-sangster.toml"),
    ),
];

pub fn parse(name: &str, text: &str) -> Result<ContestDef, String> {
    let def: ContestDef = toml::from_str(text).map_err(|e| format!("{name}: {e}"))?;
    def.validate()?;
    Ok(def)
}

/// Built-in contests, overridden or extended by `*.toml` files in `user_dir`.
/// Returns the definitions sorted by name, plus any load errors.
#[cfg(test)]
pub fn load_all(user_dir: Option<&Path>) -> (Vec<ContestDef>, Vec<String>) {
    load_with_lists(user_dir, user_dir)
}

/// [`load_all`], reading code lists (e.g. `Shire.db3`) from `list_dir`, or failing
/// that from `user_dir`, where earlier versions kept them.
pub fn load_with_lists(
    user_dir: Option<&Path>,
    list_dir: Option<&Path>,
) -> (Vec<ContestDef>, Vec<String>) {
    let mut defs = Vec::new();
    let mut errors = Vec::new();
    for (name, text) in BUILTIN {
        match parse(name, text) {
            Ok(d) => defs.push(d),
            Err(e) => errors.push(e),
        }
    }
    if let Some(entries) = user_dir.and_then(|d| std::fs::read_dir(d).ok()) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "toml") {
                continue;
            }
            let name = path.display().to_string();
            match std::fs::read_to_string(&path)
                .map_err(|e| format!("{name}: {e}"))
                .and_then(|t| parse(&name, &t))
            {
                Ok(d) => {
                    defs.retain(|x: &ContestDef| x.id != d.id);
                    defs.push(d);
                }
                Err(e) => errors.push(e),
            }
        }
    }
    // Code lists (e.g. VK Shires) are read afresh each time the contests load. A
    // missing list isn't a load error: the contest still works, and says what's
    // missing when it's used.
    let dirs: Vec<&Path> = list_dir.into_iter().chain(user_dir).collect();
    for d in &mut defs {
        codes::attach(d, &dirs);
    }
    defs.sort_by(|a, b| a.name.cmp(&b.name));
    (defs, errors)
}

#[cfg(test)]
mod tests {
    use super::engine::evaluate;
    use super::*;
    use crate::model::{LogSetup, Qso, Station};
    use chrono::{DateTime, Duration, TimeZone, Utc};

    fn def(id: &str) -> ContestDef {
        let (defs, errors) = load_all(None);
        assert!(errors.is_empty(), "{errors:?}");
        defs.into_iter().find(|d| d.id == id).unwrap()
    }

    fn setup(id: &str, start: DateTime<Utc>) -> LogSetup {
        LogSetup {
            contest_id: id.into(),
            start,
            station: Station {
                callsign: "VK3AAA".into(),
                ..Default::default()
            },
            sent_number: "10".into(),
            serial_per_band: false,
            vkcl_space: None,
            utc_offset_minutes: 600,
            location: String::new(),
            categories: Default::default(),
            bonus_bands: Default::default(),
            soapbox: String::new(),
            generic: Default::default(),
        }
    }

    fn qso(id: i64, t: DateTime<Utc>, call: &str, band: &str, mode: &str) -> Qso {
        Qso {
            id,
            time: t,
            call: call.into(),
            band: band.into(),
            mode: mode.into(),
            freq_khz: None,
            sent_rst: "59".into(),
            sent_nr: id.to_string(),
            sent_locator: String::new(),
            rcvd_rst: "59".into(),
            rcvd_nr: "1".into(),
            rcvd_locator: String::new(),
            operator: String::new(),
            sent_exch: String::new(),
            rcvd_exch: "1".into(),
            details: Default::default(),
        }
    }

    #[test]
    fn builtins_load() {
        let (defs, errors) = load_all(None);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(defs.len(), BUILTIN.len());
    }

    #[test]
    fn wia_serial_per_band_when() {
        use def::SerialPerBandWhen;
        assert_eq!(
            def("wia-vhfuhf").serial_per_band_when,
            SerialPerBandWhen::MultiOp
        );
        assert_eq!(
            def("wia-jmmfd").serial_per_band_when,
            SerialPerBandWhen::MultiTx
        );
        assert_eq!(
            def("wia-tt").serial_per_band_when,
            SerialPerBandWhen::MultiTx
        );
        assert_eq!(def("wia-rd").serial_per_band_when, SerialPerBandWhen::Never);
        assert_eq!(def("wia-ha").serial_per_band_when, SerialPerBandWhen::Never);
    }

    #[test]
    fn wia_contests_default_to_vkcl_space() {
        let (defs, errors) = load_all(None);
        assert!(errors.is_empty(), "{errors:?}");
        for d in defs {
            let wia = d.id.starts_with("wia-");
            assert_eq!(d.vkcl_space, wia, "{}", d.id);
        }
    }

    #[test]
    fn generic_contest_counts_repeat_contacts() {
        use def::ExchField;
        let start = Utc.with_ymd_and_hms(2026, 6, 1, 0, 0, 0).unwrap();
        let mut setup = setup("generic", start);
        setup.generic.name = "QRP Hours".into();
        setup.generic.duration_minutes = 120;
        setup.generic.bands = vec!["80m".into(), "40m".into()];
        setup.generic.cipher = "text".into();
        setup.generic.cipher_label = "Temp".into();
        setup.generic.include_rst = false;
        let d = def("generic").prepare(&setup);
        assert_eq!(d.name, "QRP Hours");
        assert_eq!(d.cabrillo_name, "QRP Hours");
        assert_eq!(d.bands, ["80m".to_string(), "40m".to_string()]);
        assert_eq!(d.exchange, vec![ExchField::Text]);
        assert_eq!(d.number_label, "Temp");
        let t = start + Duration::minutes(10);
        let mut a = qso(1, t, "VK2ABC", "80m", "PH");
        let mut b = qso(2, t + Duration::minutes(1), "VK2ABC", "80m", "PH");
        a.rcvd_exch = "12".into();
        b.rcvd_exch = "11".into();
        let ev = evaluate(&d, &setup, &[a, b]);
        assert_eq!((ev.score.qsos, ev.score.dupes, ev.score.total), (2, 0, 0.0));
        assert!(
            ev.results
                .iter()
                .all(|r| !r.dupe && r.points == 0.0 && r.warning.is_none())
        );
    }

    #[test]
    fn general_log() {
        let d = def("general");
        let names: Vec<&str> = crate::bands::BANDS.iter().map(|b| b.name).collect();
        assert_eq!(d.bands, names);
        let general_modes: Vec<&str> = crate::modes::GENERAL.iter().map(|m| m.0).collect();
        assert_eq!(d.modes, general_modes);
        let start = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        let s = setup("general", start);
        let qsos = vec![
            qso(1, start, "JA1ABC", "20m", "FT8"),
            qso(2, start + Duration::minutes(1), "JA1ABC", "20m", "FT8"),
            qso(3, start - Duration::days(9000), "W1AW", "40m", "CW"),
        ];
        let e = evaluate(&d, &s, &qsos);
        assert!(
            e.results
                .iter()
                .all(|r| !r.dupe && r.invalid.is_none() && r.warning.is_none())
        );
        assert!(
            e.results
                .iter()
                .all(|r| r.points == 0.0 && r.rework_at.is_none())
        );
        assert_eq!(e.score.qsos, 3);
        assert_eq!(
            e.score.by_band,
            vec![("20m".to_string(), 2), ("40m".to_string(), 1)]
        );
    }

    #[test]
    fn remembrance_day() {
        let d = def("wia-rd");
        // 0300 UTC = 1300 AEST.
        let start = Utc.with_ymd_and_hms(2026, 8, 15, 3, 0, 0).unwrap();
        let s = setup("wia-rd", start);
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            qso(1, m(5), "VK2ABC", "40m", "PH"),   // 1
            qso(2, m(10), "VK2ABC", "40m", "PH"),  // dupe
            qso(3, m(15), "VK2ABC", "40m", "CW"),  // 2
            qso(4, m(20), "VK2ABC", "40m", "RY"),  // dupe: RY counts as CW
            qso(5, m(200), "VK2ABC", "40m", "PH"), // 1, 3h later
            qso(6, m(25), "VK4XYZ", "160m", "CW"), // 2 * 2 = 4
            // 1500 UTC = 0100 AEST, inside the triple-points window.
            qso(7, m(12 * 60), "VK5DEF", "80m", "PH"), // 3
            qso(8, m(30), "JA1ABC", "20m", "PH"),      // not workable
        ];
        let e = evaluate(&d, &s, &qsos);
        let pts: Vec<f64> = e.results.iter().map(|r| r.points).collect();
        assert_eq!(pts, vec![1.0, 0.0, 2.0, 0.0, 1.0, 4.0, 3.0, 0.0]);
        assert!(e.results[1].dupe && e.results[3].dupe);
        assert_eq!(e.results[1].next_ok, Some(m(5 + 180)));
        // Only the latest counted contact per band and mode group has a countdown.
        assert_eq!(e.results[0].rework_at, None); // superseded by #5
        assert_eq!(e.results[1].rework_at, None); // dupe
        assert_eq!(e.results[2].rework_at, Some(m(15 + 180)));
        assert_eq!(e.results[4].rework_at, Some(m(200 + 180)));
        assert_eq!(e.results[5].rework_at, Some(m(25 + 180)));
        assert_eq!(e.results[6].rework_at, Some(m(12 * 60 + 180)));
        // Still counts down when the contest ends first, like the dupe message.
        let late = evaluate(&d, &s, &[qso(9, m(22 * 60), "VK5DEF", "80m", "PH")]);
        assert_eq!(late.results[0].rework_at, Some(m(22 * 60 + 180)));
        assert!(e.results[7].invalid.is_some());
        assert_eq!(e.score.total, 11.0);
        assert_eq!(e.score.dupes, 2);
    }

    #[test]
    fn trans_tasman_blocks() {
        let d = def("wia-tt");
        let start = Utc.with_ymd_and_hms(2026, 7, 18, 8, 0, 0).unwrap();
        let s = setup("wia-tt", start);
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            qso(1, m(1), "VK2ABC", "80m", "PH"),
            qso(2, m(2), "VK2XYZ", "80m", "PH"),
            qso(3, m(3), "ZL1AA", "80m", "PH"),
            qso(4, m(4), "VK2ABC", "80m", "PH"), // dupe in block 0
            qso(5, m(5), "VK2ABC", "80m", "CW"), // other mode OK
            qso(6, m(121), "VK2ABC", "80m", "PH"), // block 1 OK
        ];
        let e = evaluate(&d, &s, &qsos);
        assert!(e.results[3].dupe);
        assert_eq!(e.results[3].next_ok, Some(m(120)));
        assert!(!e.results[4].dupe && !e.results[5].dupe);
        // Block contests count down to the start of the next block.
        assert_eq!(e.results[0].rework_at, Some(m(120)));
        assert_eq!(e.results[4].rework_at, Some(m(120)));
        assert_eq!(e.results[5].rework_at, Some(m(240)));
        // Block 0: 4 QSOs x {VK2, ZL1} = 8. Block 1: 1 x {VK2} = 1.
        assert_eq!(e.score.total, 9.0);
    }

    #[test]
    fn harry_angel() {
        let d = def("wia-ha");
        let start = Utc.with_ymd_and_hms(2027, 5, 1, 10, 0, 0).unwrap();
        let s = setup("wia-ha", start);
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            qso(1, m(1), "VK4ABC", "80m", "PH"),
            qso(2, m(2), "VK4ABC", "80m", "CW"),
            qso(3, m(90), "VK4ABC", "80m", "PH"),
            qso(4, m(3), "VK4ABC", "40m", "PH"),
        ];
        let e = evaluate(&d, &s, &qsos);
        assert!(e.results[2].dupe);
        assert!(e.results[3].invalid.is_some());
        assert_eq!(e.score.total, 3.0);
    }

    #[test]
    fn john_moyle_groups() {
        let d = def("wia-jmmfd");
        let start = Utc.with_ymd_and_hms(2027, 3, 20, 1, 0, 0).unwrap();
        let s = setup("wia-jmmfd", start);
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            qso(1, m(1), "VK2ABC", "40m", "PH"),
            qso(2, m(2), "VK2XYZ", "40m", "CW"),
            qso(3, m(3), "JA1ABC", "40m", "PH"), // points, no mult
            qso(4, m(181), "VK2ABC", "40m", "PH"),
            qso(5, m(5), "VK3XX", "2m", "PH"),
        ];
        let e = evaluate(&d, &s, &qsos);
        assert!(e.results.iter().all(|r| !r.dupe && r.invalid.is_none()));
        let hf = &e.score.groups[0];
        let vhf = &e.score.groups[1];
        // HF: points 1 + 2 + 1 + 1 = 5; mults VK2|PH|0, VK2|CW|0, VK2|PH|1 = 3.
        assert_eq!((hf.points, hf.mults, hf.score), (5.0, 3, 15.0));
        assert_eq!((vhf.points, vhf.mults, vhf.score), (1.0, 1, 1.0));
        assert_eq!(e.score.total, 16.0);
    }

    #[test]
    fn vhf_distance_and_squares() {
        let d = def("wia-vhfuhf");
        let start = Utc.with_ymd_and_hms(2026, 9, 19, 1, 0, 0).unwrap();
        let s = setup("wia-vhfuhf", start);
        let m = |n| start + Duration::minutes(n);
        let q = |id, t, call: &str, band: &str, mine: &str, theirs: &str| {
            let mut q = qso(id, t, call, band, "PH");
            q.sent_locator = mine.into();
            q.rcvd_locator = theirs.into();
            q
        };
        let qsos = vec![
            q(1, m(1), "VK3ABC", "2m", "QF22le", "QF22le"), // same sub-square: 0
            q(2, m(2), "VK2XYZ", "70cm", "QF22le", "QF56od"), // ~710 km x 2.7
            q(3, m(30), "VK2XYZ", "70cm", "QF22le", "QF56od"), // dupe
            q(4, m(31), "VK2XYZ", "70cm", "QF32aa", "QF56od"), // I moved square: OK
            q(5, m(32), "VK2XYZ", "2m", "QF22le", "QF56od"), // other band OK
        ];
        let e = evaluate(&d, &s, &qsos);
        assert_eq!(e.results[0].points, 0.0);
        assert!(e.results[2].dupe);
        assert!(!e.results[3].dupe && !e.results[4].dupe);
        let km = e.results[1].distance_km.unwrap();
        let tapered = if km > 700.0 {
            700.0 + (km - 700.0) / 100.0
        } else {
            km
        };
        let expected = tapered * 2.7;
        assert!((e.results[1].points - expected).abs() < 1e-9);
    }

    fn ross_steps(km: f64) -> f64 {
        let km = (km * 1_000.0).round() / 1_000.0;
        (km / 100.0).floor() + 1.0
    }

    #[test]
    fn ross_hull_steps_days_and_modes() {
        let d = def("wia-rosshull");
        let start = Utc.with_ymd_and_hms(2027, 1, 1, 0, 0, 0).unwrap();
        let day = |n: i64| start + Duration::minutes(n * 1440 + 30);
        let at = |id, t, call: &str, band: &str, mode: &str| {
            let mut q = qso(id, t, call, band, mode);
            q.sent_locator = "QF22le".into();
            q.rcvd_locator = "QF22le".into();
            q
        };

        // Same sub-square is 0 km, which is still one 100 km step.
        let factors = [
            ("6m", 2.0),
            ("2m", 3.0),
            ("70cm", 5.0),
            ("1.2G", 8.0),
            ("10G", 10.0),
        ];
        let qsos: Vec<_> = factors
            .iter()
            .enumerate()
            .map(|(i, (band, _))| at(i as i64 + 1, day(0), "VK1AAA", band, "PH"))
            .collect();
        let e = evaluate(&d, &setup("wia-rosshull", start), &qsos);
        for (i, (_, factor)) in factors.iter().enumerate() {
            assert_eq!(e.results[i].points, *factor, "{}", qsos[i].band);
            assert_eq!(e.results[i].distance_km, Some(0.0));
        }

        // A real path uses the same step count the scorer does, times the 2 m factor.
        let mut far = qso(1, day(0), "VK2XYZ", "2m", "PH");
        far.sent_locator = "QF22le".into();
        far.rcvd_locator = "QF56od".into();
        let e = evaluate(&d, &setup("wia-rosshull", start), &[far.clone()]);
        let km = e.results[0].distance_km.unwrap();
        assert!(km > 100.0, "{km}");
        assert_eq!(e.results[0].points, ross_steps(km) * 3.0);

        // Once per station, band and mode on each UTC day. RTTY is digital.
        let qsos = vec![
            at(1, day(0), "VK2XYZ", "2m", "PH"),
            at(2, day(0) + Duration::minutes(10), "VK2XYZ", "2m", "PH"),
            at(3, day(0), "VK2XYZ", "2m", "CW"),
            at(4, day(0), "VK2XYZ", "6m", "PH"),
            at(5, day(0), "VK2XYZ", "2m", "DG"),
            at(6, day(0) + Duration::minutes(20), "VK2XYZ", "2m", "RY"),
            at(7, day(1), "VK2XYZ", "2m", "PH"),
        ];
        let e = evaluate(&d, &setup("wia-rosshull", start), &qsos);
        assert_eq!(
            dupe_of(&e),
            vec![false, true, false, false, false, true, false]
        );
        assert_eq!(e.results[1].next_ok, Some(start + Duration::minutes(1440)));

        // Phone: day 0 = 30, day 1 = 18, day 2 = 3. CW: day 0 = 3, day 1 = 3, day 2 = 30.
        // Best two days per mode is 48 + 33 = 81. The two best combined days would be 66.
        let mut qsos = Vec::new();
        let mut id = 1;
        for (day_n, phone, cw) in [(0, 10, 1), (1, 6, 1), (2, 1, 10)] {
            for n in 0..phone {
                qsos.push(at(
                    id,
                    day(day_n) + Duration::minutes(n),
                    &format!("VK{n}PH"),
                    "2m",
                    "PH",
                ));
                id += 1;
            }
            for n in 0..cw {
                qsos.push(at(
                    id,
                    day(day_n) + Duration::minutes(40 + n),
                    &format!("VK{n}CW"),
                    "2m",
                    "CW",
                ));
                id += 1;
            }
        }
        let mut two = setup("wia-rosshull", start);
        two.categories
            .insert("CATEGORY-TIME".into(), "2-DAYS".into());
        two.categories
            .insert("CATEGORY-MODE".into(), "MIXED".into());
        let e = evaluate(&d, &two, &qsos);
        assert_eq!(e.score.groups.len(), 3);
        assert_eq!(e.score.groups[0].name, "Phone · best 2 days");
        assert_eq!(
            (e.score.groups[0].points, e.score.groups[0].qsos),
            (48.0, 16)
        );
        assert_eq!(e.score.groups[1].name, "CW · best 2 days");
        assert_eq!(
            (e.score.groups[1].points, e.score.groups[1].qsos),
            (33.0, 11)
        );
        assert_eq!((e.score.groups[2].points, e.score.groups[2].qsos), (0.0, 0));
        assert_eq!(e.score.total, 81.0);

        two.categories.insert("CATEGORY-MODE".into(), "SSB".into());
        let e = evaluate(&d, &two, &qsos);
        assert_eq!(e.score.groups.len(), 1);
        assert_eq!(e.score.total, 48.0);

        let mut week = setup("wia-rosshull", start);
        week.categories
            .insert("CATEGORY-TIME".into(), "7-DAYS".into());
        let e = evaluate(&d, &week, &qsos);
        // Three days in the log, so all of them count: phone 51 + CW 36.
        assert_eq!(e.score.total, 87.0);
    }

    fn nz_qso(id: i64, t: DateTime<Utc>, call: &str, band: &str, mode: &str, theirs: &str) -> Qso {
        let mut q = qso(id, t, call, band, mode);
        q.sent_locator = "RF73hc".into();
        q.rcvd_locator = theirs.into();
        q
    }

    #[test]
    fn nzart_vhf_table_periods_and_bonuses() {
        let d = def("nzart-vhf-dx");
        // 0400 UTC = 1700 NZDT.
        let start = Utc.with_ymd_and_hms(2027, 2, 13, 4, 0, 0).unwrap();
        let mut s = setup("nzart-vhf-dx", start);
        let m = |n| start + Duration::minutes(n);
        // From RF73hc: RF73jb 15.5 km, RF72lc 115 km, RE78ir 487 km, RE66hq 733 km.
        let qsos = vec![
            nz_qso(1, m(1), "ZL1AAA", "2m", "PH", "RF73jb"),  // 1
            nz_qso(2, m(5), "ZL1AAA", "2m", "PH", "RF73jb"),  // dupe in this hour
            nz_qso(3, m(61), "ZL1AAA", "2m", "PH", "RF73jb"), // next hour: 1
            nz_qso(4, m(62), "ZL1AAA", "70cm", "CW", "RF72lc"), // 10
            nz_qso(5, m(63), "ZL2BBB", "6m", "DG", "RE66hq"), // 25 x 1.5 = 37.5 -> 38
            nz_qso(6, m(64), "ZL3CCC", "2m", "RY", "RE78ir"), // 20 x 1.5 = 30
            nz_qso(7, m(400), "ZL4DDD", "2m", "PH", "RE78ir"), // between periods: 20, warned
            nz_qso(8, m(841), "ZL4DDD", "1.2G", "PH", "RF73jb"), // 15.5 x 0.2 = 3.1 -> 3
        ];
        let e = evaluate(&d, &s, &qsos);
        let pts: Vec<f64> = e.results.iter().map(|r| r.points).collect();
        assert_eq!(pts, vec![1.0, 0.0, 1.0, 10.0, 38.0, 30.0, 20.0, 3.0]);
        assert!(e.results[1].dupe);
        assert_eq!(e.results[1].next_ok, Some(m(60)));
        assert!(
            e.results[6]
                .warning
                .as_deref()
                .unwrap()
                .contains("operating periods")
        );
        assert!(e.results[7].warning.is_none());
        let groups: Vec<(&str, f64)> = e
            .score
            .groups
            .iter()
            .filter(|g| g.qsos > 0)
            .map(|g| (g.name.as_str(), g.score))
            .collect();
        assert_eq!(
            groups,
            vec![("6m", 38.0), ("2m", 52.0), ("70cm", 10.0), ("1.2G", 3.0)]
        );
        assert_eq!(e.score.total, 103.0);

        // QRP x1.5 then field station x1.2, applied to the rounded basic score.
        s.categories.insert("CATEGORY-POWER".into(), "QRP".into());
        s.categories
            .insert("CATEGORY-STATION".into(), "PORTABLE".into());
        let e = evaluate(&d, &s, &qsos);
        let pts: Vec<f64> = e.results.iter().map(|r| r.points).collect();
        assert_eq!(pts, vec![2.0, 0.0, 2.0, 18.0, 68.0, 54.0, 36.0, 5.0]);

        let sheet = crate::export::scoresheet::render(&d, &s, &qsos, &e);
        assert!(sheet.contains("Bonuses applied,QRP x1.5 PORTABLE x1.2\r\n"));
        assert!(sheet.contains("2027-02-13,0405,1,ZL1AAA,PH,59,2,59,1,RF73JB,,0,2,Dupe\r\n"));
        assert!(sheet.contains("Band total,2m,94\r\n"));
        assert!(sheet.ends_with("Claimed score,185\r\n"));

        // QRP claimed on 2m and 70cm only; the field station bonus still applies everywhere.
        s.bonus_bands
            .insert("CATEGORY-POWER".into(), vec!["70cm".into(), "2m".into()]);
        let e = evaluate(&d, &s, &qsos);
        let pts: Vec<f64> = e.results.iter().map(|r| r.points).collect();
        assert_eq!(pts, vec![2.0, 0.0, 2.0, 18.0, 45.0, 54.0, 36.0, 4.0]);
        let sheet = crate::export::scoresheet::render(&d, &s, &qsos, &e);
        assert!(sheet.contains("Bonuses applied,\"QRP x1.5 (2m, 70cm) PORTABLE x1.2\"\r\n"));

        // No bands ticked: no QRP bonus, whatever the power category says.
        s.bonus_bands.insert("CATEGORY-POWER".into(), vec![]);
        let e = evaluate(&d, &s, &qsos);
        assert_eq!(e.results[0].points, 1.0);
    }

    #[test]
    fn nzart_vhf_repeat_contacts() {
        // Clause 8: once per band in an hour. Another band is a new contact.
        // Crossing the hour needs 5 minutes, unless another station was worked
        // on that band in between.
        for id in ["nzart-vhf-fd", "nzart-vhf-dx", "nzart-vhf-lowband"] {
            let d = def(id);
            let start = Utc.with_ymd_and_hms(2026, 12, 5, 4, 0, 0).unwrap();
            let s = setup(id, start);
            let m = |n| start + Duration::minutes(n);
            let qsos = vec![
                nz_qso(1, m(10), "ZL1AAA", "2m", "PH", "RF73jb"),
                nz_qso(2, m(12), "ZL1AAA", "2m", "PH", "RF73jb"), // same band, same hour
                nz_qso(3, m(14), "ZL1AAA", "70cm", "PH", "RF73jb"), // other band, same hour
                nz_qso(4, m(56), "ZL3CCC", "2m", "PH", "RF73jb"),
                nz_qso(5, m(60), "ZL3CCC", "2m", "PH", "RF73jb"), // 4 min later, next hour, nobody else
                nz_qso(6, m(57), "ZL4DDD", "6m", "PH", "RF73jb"),
                nz_qso(7, m(59), "ZL5EEE", "6m", "PH", "RF73jb"), // someone else on 6m
                nz_qso(8, m(61), "ZL4DDD", "6m", "PH", "RF73jb"), // 4 min later, next hour, after ZL5EEE
                nz_qso(9, m(115), "ZL6FFF", "70cm", "PH", "RF73jb"),
                nz_qso(10, m(120), "ZL6FFF", "70cm", "PH", "RF73jb"), // exactly 5 min, next hour
                nz_qso(11, m(176), "ZL7GGG", "2m", "PH", "RF73jb"), // 4 min before the hour
                nz_qso(12, m(178), "ZL7GGG", "2m", "PH", "RF73jb"), // same hour: again is 5 min, not the hour
                nz_qso(13, m(176), "ZL8HHH", "70cm", "PH", "RF73jb"),
                nz_qso(14, m(177), "ZL9JJJ", "70cm", "PH", "RF73jb"), // lifts ZL8HHH's extra wait
            ];
            let e = evaluate(&d, &s, &qsos);
            let dupes: Vec<bool> = e.results.iter().map(|r| r.dupe).collect();
            assert_eq!(
                dupes,
                vec![
                    false, true, false, false, true, false, false, false, false, false, false, true,
                    false, false
                ],
                "{id}"
            );
            assert_eq!(e.results[1].next_ok, Some(m(60)), "{id}");
            assert_eq!(e.results[4].next_ok, Some(m(61)), "{id}");
            // Early in the hour, the again timer is the next hour.
            assert_eq!(e.results[0].rework_at, Some(m(60)), "{id}");
            // Four minutes before the hour, and still the last station on the band:
            // the again timer runs five minutes, past the hour.
            assert_eq!(e.results[10].rework_at, Some(m(181)), "{id}");
            assert_eq!(e.results[11].next_ok, Some(m(181)), "{id}");
            // Another station on the band drops the extra wait back to the hour.
            assert_eq!(e.results[3].rework_at, Some(m(60)), "{id}");
            assert_eq!(e.results[5].rework_at, Some(m(60)), "{id}");
            assert_eq!(e.results[12].rework_at, Some(m(180)), "{id}");
            assert_eq!(e.results[13].rework_at, Some(m(182)), "{id}");
            assert!(!e.results[2].dupe && e.results[2].points > 0.0, "{id}");
            assert!(!e.results[7].dupe && e.results[7].points > 0.0, "{id}");
            assert!(!e.results[9].dupe && e.results[9].points > 0.0, "{id}");
        }
        assert_eq!(def("nzart-vhf-microwave").rework.bridge_minutes, 5);
    }

    fn hf(id: i64, t: DateTime<Utc>, call: &str, band: &str, mode: &str, branch: &str) -> Qso {
        let mut q = qso(id, t, call, band, mode);
        q.sent_exch = "10".into();
        q.rcvd_exch = branch.into();
        q
    }

    #[test]
    fn jock_white_periods_and_branches() {
        let d = def("nzart-jwmfd");
        assert!(d.serial_per_band);
        // 0200 UTC = 1500 NZDT.
        let start = Utc.with_ymd_and_hms(2027, 2, 27, 2, 0, 0).unwrap();
        let mut s = setup("nzart-jwmfd", start);
        s.station.callsign = "ZL2ZZZ".into();
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            hf(1, m(1), "ZL2AAA", "80m", "PH", "25"), // 3, mult 25 80m PH
            hf(2, m(2), "ZL2AAA", "80m", "PH", "25"), // dupe this hour
            hf(3, m(3), "ZL2AAA", "80m", "CW", "25"), // 5, mult 25 80m CW
            hf(4, m(4), "ZL2AAA", "40m", "PH", "25"), // 3, mult 25 40m PH
            hf(5, m(61), "ZL2AAA", "80m", "PH", "25"), // next hour: 3
            hf(6, m(62), "ZL2BBB", "80m", "PH", "25"), // same branch: 3, no mult
            hf(7, m(63), "ZL3CCC", "80m", "PH", "10"), // own branch: 3, no mult
            hf(8, m(64), "ZL4DDD", "80m", "PH", "00"), // home station: 3, no mult
            hf(9, m(65), "VK2XYZ", "80m", "CW", ""),  // overseas, no branch: 5
            hf(10, m(66), "ZL1EEE", "80m", "CW", ""), // branch missing: 5, warned
            hf(11, m(600), "ZL1FFF", "80m", "PH", "030"), // between periods: 3, mult 30
        ];
        let e = evaluate(&d, &s, &qsos);
        let pts: Vec<f64> = e.results.iter().map(|r| r.points).collect();
        assert_eq!(
            pts,
            vec![3.0, 0.0, 5.0, 3.0, 3.0, 3.0, 3.0, 3.0, 5.0, 5.0, 3.0]
        );
        let mults: Vec<bool> = e.results.iter().map(|r| r.new_mult).collect();
        assert_eq!(
            mults,
            vec![
                true, false, true, true, false, false, false, false, false, false, true
            ]
        );
        assert_eq!(e.results[0].mult, "25");
        assert_eq!(e.results[10].mult, "30");
        assert!(e.results[1].dupe);
        assert_eq!(e.results[1].next_ok, Some(m(60)));
        assert!(e.results[8].warning.is_none());
        assert!(
            e.results[9]
                .warning
                .as_deref()
                .unwrap()
                .contains("branch missing")
        );
        assert!(
            e.results[10]
                .warning
                .as_deref()
                .unwrap()
                .contains("operating periods")
        );
        // 36 points x 4 branch multipliers.
        assert_eq!(e.score.total, 144.0);

        let sheet = crate::export::scoresheet::render(&d, &s, &qsos, &e);
        assert!(sheet.contains(
            "Date,Time UTC,Period,Call,Mode,Sent RST,Sent Nr,Sent Branch,Rcvd RST,Rcvd Nr,Rcvd Branch,Points,Running total,New mult,Note\r\n"
        ));
        assert!(sheet.contains("2027-02-27,0302,2,ZL2BBB,PH,59,6,10,59,1,25,3,14,,\r\n"));
        assert!(sheet.contains("80m,CW,3,15,1\r\n"));
    }

    #[test]
    fn sangster_half_hours_and_overseas_points() {
        let d = def("nzart-sangster");
        let start = Utc.with_ymd_and_hms(2027, 5, 15, 8, 0, 0).unwrap();
        let mut s = setup("nzart-sangster", start);
        s.station.callsign = "ZL2ZZZ".into();
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            hf(1, m(1), "ZL1AAA", "80m", "CW", "05"),  // 5, mult 5
            hf(2, m(20), "ZL1AAA", "80m", "CW", "5"),  // dupe this half hour
            hf(3, m(31), "ZL1AAA", "80m", "CW", "5"),  // 5
            hf(4, m(32), "VK2XYZ", "80m", "CW", ""),   // overseas: 10
            hf(5, m(33), "ZL3BBB", "80m", "CW", "10"), // own branch: 5, no mult
            hf(6, m(34), "ZL4CCC", "80m", "CW", "7"),  // 5, mult 7
        ];
        let e = evaluate(&d, &s, &qsos);
        let pts: Vec<f64> = e.results.iter().map(|r| r.points).collect();
        assert_eq!(pts, vec![5.0, 0.0, 5.0, 10.0, 5.0, 5.0]);
        assert_eq!(e.results[1].next_ok, Some(m(30)));
        assert!(e.results[3].warning.is_none());
        assert_eq!(e.score.total, 30.0 * 2.0);
    }

    #[test]
    fn memorial_modes_and_oceania_mults() {
        let d = def("nzart-memorial");
        let start = Utc.with_ymd_and_hms(2027, 7, 3, 8, 0, 0).unwrap();
        let mut s = setup("nzart-memorial", start);
        s.station.callsign = "ZL2ZZZ".into();
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            qso(1, m(1), "ZL1AAA", "80m", "PH"),  // 1, mult ZL1 PH
            qso(2, m(5), "ZL1AAA", "80m", "CW"),  // 2, mult ZL1 CW
            qso(3, m(10), "ZL1AAA", "80m", "PH"), // dupe
            qso(4, m(61), "ZL1AAA", "80m", "PH"), // next hour: 1
            qso(5, m(62), "VK2ABC", "80m", "CW"), // 2, mult VK2 CW
            qso(6, m(63), "JA1ABC", "80m", "PH"), // 1, not Oceania
            qso(7, m(64), "FK8XX", "80m", "PH"),  // 1, mult FK8 PH
        ];
        let e = evaluate(&d, &s, &qsos);
        let pts: Vec<f64> = e.results.iter().map(|r| r.points).collect();
        assert_eq!(pts, vec![1.0, 2.0, 0.0, 1.0, 2.0, 1.0, 1.0]);
        assert!(!e.results[5].new_mult && e.results[6].new_mult);
        assert_eq!(e.score.total, 8.0 * 4.0);
    }

    #[test]
    fn nzart_band_sets_and_sessions() {
        let start = Utc.with_ymd_and_hms(2027, 4, 3, 4, 0, 0).unwrap();
        let m = |n| start + Duration::minutes(n);

        let low = def("nzart-vhf-lowband");
        let s = setup("nzart-vhf-lowband", start);
        let qsos = vec![
            nz_qso(1, m(1), "ZL1AAA", "1.2G", "PH", "RF73jb"),
            // 1250 minutes in: 1254 NZST after daylight saving ends.
            nz_qso(2, m(1254), "ZL1AAA", "2m", "PH", "RF73jb"),
        ];
        let e = evaluate(&low, &s, &qsos);
        assert!(e.results[0].invalid.is_some());
        assert!(e.results[1].invalid.is_none() && e.results[1].warning.is_none());

        let mw = def("nzart-vhf-microwave");
        let s = setup("nzart-vhf-microwave", start);
        let mut q = nz_qso(1, m(1), "ZL1AAA", "10G", "PH", "RF73jb12");
        q.sent_locator = "RF73hc34".into();
        let e = evaluate(
            &mw,
            &s,
            &[q.clone(), nz_qso(2, m(2), "ZL1AAA", "2m", "PH", "RF73jb")],
        );
        assert!(e.results[1].invalid.is_some());
        let km = e.results[0].distance_km.unwrap();
        assert_eq!(e.results[0].points, km.round());
        assert!(
            (km - 15.52).abs() > 0.01,
            "8-character locators should be used"
        );
    }

    /// VK Shires, with the WIA's Shire.db3 (a small sample) in the contests folder.
    fn shires_with_list(name: &str) -> ContestDef {
        let dir = codes::tests::test_dir(name);
        codes::tests::write_sample(&dir.join("Shire.db3"));
        let (defs, errors) = load_all(Some(&dir));
        assert!(errors.is_empty(), "{errors:?}");
        defs.into_iter().find(|d| d.id == "wia-vkshires").unwrap()
    }

    fn shire_qso(id: i64, t: DateTime<Utc>, call: &str, band: &str, mode: &str, exch: &str) -> Qso {
        let mut q = qso(id, t, call, band, mode);
        q.rcvd_exch = exch.into();
        q
    }

    #[test]
    fn vk_shires_scoring() {
        let d = shires_with_list("shires-scoring");
        assert_eq!(d.number_names.len(), 4);
        assert!(d.number_list_error.is_none());
        let start = Utc.with_ymd_and_hms(2026, 6, 6, 0, 0, 0).unwrap();
        let s = setup("wia-vkshires", start);
        let m = |min: i64| start + Duration::minutes(min);
        let qsos = [
            // Typed in lower case: still shire BU4.
            shire_qso(1, m(10), "VK4ABC", "40m", "PH", "bu4"),
            // Same station, band and mode in the same 4-hour slot: dupe.
            shire_qso(2, m(60), "VK4ABC", "40m", "PH", "BU4"),
            // CW is a separate contact and a separate multiplier.
            shire_qso(3, m(65), "VK4ABC", "40m", "CW", "BU4"),
            // The next slot starts at 04:00: workable again, but not a new multiplier.
            shire_qso(4, m(245), "VK4ABC", "40m", "PH", "BU4"),
            // A DX station's CQ zone is a multiplier too.
            shire_qso(5, m(300), "ZL1AMO", "20m", "PH", "32"),
            // Not on the list: warned, and not a multiplier.
            shire_qso(6, m(310), "VK5XYZ", "20m", "PH", "ZZ5"),
            // Nothing received.
            shire_qso(7, m(320), "VK2XYZ", "20m", "PH", ""),
            // 6 m isn't a contest band.
            shire_qso(8, m(330), "VK2XYZ", "6m", "PH", "AD5"),
        ];
        let e = evaluate(&d, &s, &qsos);
        let r = &e.results;
        assert!(r[0].new_mult && r[0].warning.is_none());
        assert_eq!(r[0].mult, "BU4");
        assert!(r[1].dupe);
        assert!(r[2].new_mult);
        assert!(!r[3].dupe && !r[3].new_mult);
        assert!(r[4].new_mult && r[4].warning.is_none());
        assert_eq!(
            r[5].warning.as_deref(),
            Some("ZZ5 is not a listed shire or a CQ zone")
        );
        assert!(!r[5].new_mult && r[5].mult.is_empty());
        assert_eq!(r[6].warning.as_deref(), Some("Received shire/zone missing"));
        assert!(r[7].invalid.is_some());
        // 6 contacts x 3 multipliers (BU4 on 40 m PH and CW, zone 32 on 20 m PH).
        assert_eq!(e.score.qsos, 6);
        assert_eq!(e.score.groups[0].mults, 3);
        assert_eq!(e.score.total, 18.0);
    }

    #[test]
    fn vk_shires_rovers() {
        let d = shires_with_list("shires-rovers");
        let start = Utc.with_ymd_and_hms(2026, 6, 6, 0, 0, 0).unwrap();
        let m = |min: i64| start + Duration::minutes(min);
        let from = |mut q: Qso, shire: &str| {
            q.sent_exch = shire.into();
            q
        };

        // Working a rover: each new shire it's in is a new contact.
        let s = setup("wia-vkshires", start);
        let e = evaluate(
            &d,
            &s,
            &[
                shire_qso(1, m(10), "VK4ROV", "40m", "PH", "BU4"),
                shire_qso(2, m(40), "VK4ROV", "40m", "PH", "BN4"),
                shire_qso(3, m(50), "VK4ROV", "40m", "PH", "BN4"),
            ],
        );
        assert!(!e.results[1].dupe && e.results[2].dupe);

        // As a rover: the same shire counts again from each shire you're in, and
        // the same station can be worked again once you've moved.
        let mut s = setup("wia-vkshires", start);
        s.categories
            .insert("CATEGORY-STATION".into(), "ROVER".into());
        assert!(d.is_rover(&s));
        let e = evaluate(
            &d,
            &s,
            &[
                from(shire_qso(1, m(10), "VK5XYZ", "40m", "PH", "AD5"), "BU4"),
                from(shire_qso(2, m(12), "VK5XYZ", "40m", "PH", "AD5"), "BU4"),
                // Moved, but only 3 minutes after the last contact.
                from(shire_qso(3, m(15), "VK5XYZ", "40m", "PH", "AD5"), "BN4"),
                from(shire_qso(4, m(30), "VK2ABC", "40m", "PH", "XX0"), "BN4"),
            ],
        );
        let r = &e.results;
        assert!(r[0].new_mult && r[1].dupe);
        assert!(!r[2].dupe && r[2].new_mult);
        assert_eq!(
            r[2].warning.as_deref(),
            Some("Less than 5 minutes after the last contact from BU4")
        );
        assert!(r[3].warning.is_none());
        assert_eq!(e.score.groups[0].mults, 3);

        // A fixed station's multipliers count once, whatever it sent.
        let s = setup("wia-vkshires", start);
        let e = evaluate(
            &d,
            &s,
            &[
                from(shire_qso(1, m(10), "VK5XYZ", "40m", "PH", "AD5"), "BU4"),
                from(shire_qso(2, m(15), "VK5ABC", "40m", "PH", "AD5"), "BN4"),
            ],
        );
        assert!(!e.results[1].new_mult && e.results[1].warning.is_none());
    }

    #[test]
    fn vk_shires_meanings() {
        let d = shires_with_list("shires-meanings");
        assert_eq!(d.number_meaning(" bu4 ").as_deref(), Some("Bundaberg, Qld"));
        assert_eq!(d.number_meaning("05").as_deref(), Some("CQ zone 5"));
        assert_eq!(d.number_meaning("41"), None);
        assert_eq!(d.number_meaning("0"), None);
        assert_eq!(d.number_valid("ZZ5"), Some(false));
        // Other contests' numbers have no list, so nothing is said about them.
        assert_eq!(def("nzart-sangster").number_meaning("10"), None);
        assert_eq!(def("nzart-sangster").number_valid("10"), None);
    }

    #[test]
    fn vk_shires_without_list() {
        let dir = codes::tests::test_dir("shires-no-list");
        let (defs, errors) = load_all(Some(&dir));
        assert!(
            errors.is_empty(),
            "a missing list isn't a load error: {errors:?}"
        );
        let d = defs.into_iter().find(|d| d.id == "wia-vkshires").unwrap();
        let why = d.number_list_error.clone().unwrap();
        assert!(
            why.contains("Shire.db3 not found") && why.contains("Lookups"),
            "{why}"
        );
        // Without the list, codes can't be checked: any code counts, nothing is warned.
        let start = Utc.with_ymd_and_hms(2026, 6, 6, 0, 0, 0).unwrap();
        let s = setup("wia-vkshires", start);
        let e = evaluate(&d, &s, &[shire_qso(1, start, "VK5XYZ", "20m", "PH", "zz5")]);
        assert!(e.results[0].new_mult && e.results[0].warning.is_none());
        assert_eq!(e.results[0].mult, "ZZ5");
    }

    #[test]
    fn vk_shires_list_replaced() {
        // The list is read again each time the contests load, so a new file is picked up.
        let dir = codes::tests::test_dir("shires-replaced");
        let path = dir.join("Shire.db3");
        codes::tests::write_sample(&path);
        let shires = |dir: &Path| {
            load_all(Some(dir))
                .0
                .into_iter()
                .find(|d| d.id == "wia-vkshires")
                .unwrap()
        };
        assert_eq!(shires(&dir).number_valid("NEW9"), Some(false));
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute(
                "INSERT INTO shireTbl (shire_stateName, shire_shireName, shire_shireCode)
                 VALUES ('Qld', 'Newtown', 'NE4')",
                [],
            )
            .unwrap();
        assert_eq!(
            shires(&dir).number_meaning("NE4").as_deref(),
            Some("Newtown, Qld")
        );
    }

    fn dupe_of(e: &engine::Evaluation) -> Vec<bool> {
        e.results.iter().map(|r| r.dupe).collect()
    }

    #[test]
    fn only_nzart_vhf_waits_five_minutes_across_a_period() {
        for id in [
            "general",
            "generic",
            "wia-rd",
            "wia-ha",
            "wia-tt",
            "wia-jmmfd",
            "wia-vhfuhf",
            "wia-rosshull",
            "wia-vkshires",
            "nzart-jwmfd",
            "nzart-sangster",
            "nzart-memorial",
        ] {
            assert_eq!(def(id).rework.bridge_minutes, 0, "{id}");
        }
    }

    #[test]
    fn remembrance_day_rework_edges() {
        // Again after 3 hours on the same band and mode. Another band inside
        // that window is a new contact. The second at exactly 3 hours counts.
        let d = def("wia-rd");
        let start = Utc.with_ymd_and_hms(2026, 8, 15, 3, 0, 0).unwrap();
        let s = setup("wia-rd", start);
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            qso(1, m(10), "VK2ABC", "40m", "PH"),
            qso(2, m(189), "VK2ABC", "40m", "PH"), // 179 minutes: still too soon
            qso(3, m(190), "VK2ABC", "40m", "PH"), // exactly 3 hours
            qso(4, m(11), "VK2ABC", "20m", "PH"),  // other band, inside the window
        ];
        let e = evaluate(&d, &s, &qsos);
        assert_eq!(dupe_of(&e), vec![false, true, false, false]);
        assert_eq!(e.results[1].next_ok, Some(m(190)));
        assert!(e.results[2].points > 0.0 && e.results[3].points > 0.0);
    }

    #[test]
    fn harry_angel_rework_edges() {
        // Once per mode for the whole sprint. Time never reopens it, and the
        // call is matched however it was typed. 80 m is the only band.
        let d = def("wia-ha");
        let start = Utc.with_ymd_and_hms(2027, 5, 1, 10, 0, 0).unwrap();
        let s = setup("wia-ha", start);
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            qso(1, m(1), "VK4ABC", "80m", "PH"),
            qso(2, m(2), "vk4abc", "80m", "PH"),
            qso(3, m(105), "VK4ABC", "80m", "CW"),
            qso(4, m(3), "VK4ABC", "40m", "PH"),
        ];
        let e = evaluate(&d, &s, &qsos);
        assert!(e.results[1].dupe && e.results[1].next_ok.is_none());
        assert!(!e.results[2].dupe && e.results[2].points == 2.0);
        assert!(e.results[3].invalid.is_some() && !e.results[3].dupe);
    }

    #[test]
    fn trans_tasman_rework_edges() {
        // Once per band and mode in each 2-hour block. RTTY and digital are one
        // mode. The first minute of the next block counts; there is no extra wait.
        let d = def("wia-tt");
        let start = Utc.with_ymd_and_hms(2026, 7, 18, 8, 0, 0).unwrap();
        let s = setup("wia-tt", start);
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            qso(1, m(1), "VK2ABC", "80m", "PH"),
            qso(2, m(119), "VK2ABC", "80m", "PH"), // still block 0
            qso(3, m(2), "VK2ABC", "40m", "PH"),   // other band, same block
            qso(4, m(3), "VK2ABC", "80m", "RY"),
            qso(5, m(4), "VK2ABC", "80m", "DG"), // same mode group as RTTY
            qso(6, m(119), "ZL1AA", "160m", "CW"),
            qso(7, m(120), "ZL1AA", "160m", "CW"), // 1 minute later, next block
        ];
        let e = evaluate(&d, &s, &qsos);
        assert_eq!(
            dupe_of(&e),
            vec![false, true, false, false, true, false, false]
        );
        assert_eq!(e.results[1].next_ok, Some(m(120)));
        assert_eq!(e.results[4].next_ok, Some(m(120)));
        assert!(
            e.results[2].new_mult,
            "a prefix counts again on another band"
        );
        assert!(
            e.results[6].new_mult,
            "a prefix counts again in the next block"
        );
    }

    #[test]
    fn john_moyle_rework_edges() {
        // Once per band and mode in each 3-hour block. Crossing the block by a
        // minute is a new contact.
        let d = def("wia-jmmfd");
        let start = Utc.with_ymd_and_hms(2027, 3, 20, 1, 0, 0).unwrap();
        let s = setup("wia-jmmfd", start);
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            qso(1, m(1), "VK2ABC", "40m", "PH"),
            qso(2, m(179), "VK2ABC", "40m", "PH"),
            qso(3, m(180), "VK2ABC", "40m", "PH"),
            qso(4, m(2), "VK2ABC", "80m", "PH"),
            qso(5, m(3), "VK2ABC", "40m", "CW"),
            qso(6, m(176), "ZL1QQ", "20m", "PH"),
            qso(7, m(180), "ZL1QQ", "20m", "PH"), // 4 minutes later, next block
        ];
        let e = evaluate(&d, &s, &qsos);
        assert_eq!(
            dupe_of(&e),
            vec![false, true, false, false, false, false, false]
        );
        assert_eq!(e.results[1].next_ok, Some(m(180)));
        assert!(e.results[2].new_mult && e.results[3].new_mult && e.results[4].new_mult);
        assert!(e.results[6].new_mult && e.results[6].points > 0.0);
    }

    #[test]
    fn wia_vhf_rework_edges() {
        // Again after 2 hours on a band, whatever the mode. Either station moving
        // to a new 4-character square allows it straight away. A new sub-square
        // in the same square does not.
        let d = def("wia-vhfuhf");
        let start = Utc.with_ymd_and_hms(2026, 9, 19, 1, 0, 0).unwrap();
        let s = setup("wia-vhfuhf", start);
        let m = |n| start + Duration::minutes(n);
        let at = |id, t, call: &str, band: &str, mode: &str, theirs: &str| {
            let mut q = qso(id, t, call, band, mode);
            q.sent_locator = "QF22le".into();
            q.rcvd_locator = theirs.into();
            q
        };
        let qsos = vec![
            at(1, m(0), "VK3AAA", "6m", "PH", "QF22aa"),
            at(2, m(120), "VK3AAA", "6m", "PH", "QF22aa"), // exactly 2 hours
            at(3, m(0), "VK3BBB", "6m", "PH", "QF22aa"),
            at(4, m(119), "VK3BBB", "6m", "PH", "QF22aa"),
            at(5, m(1), "VK3CCC", "2m", "PH", "QF22aa"),
            at(6, m(2), "VK3CCC", "70cm", "PH", "QF22aa"), // other band
            at(7, m(3), "VK3DDD", "2m", "PH", "QF22aa"),
            at(8, m(4), "VK3DDD", "2m", "PH", "QF56od"), // they changed square
            at(9, m(5), "VK3EEE", "2m", "PH", "QF22aa"),
            at(10, m(6), "VK3EEE", "2m", "PH", "QF22xx"), // same square
            at(11, m(7), "VK3FFF", "2m", "PH", "QF22aa"),
            at(12, m(8), "VK3FFF", "2m", "CW", "QF22aa"), // mode is not part of the rule
        ];
        let e = evaluate(&d, &s, &qsos);
        assert_eq!(
            dupe_of(&e),
            vec![
                false, false, false, true, false, false, false, false, false, true, false, true
            ]
        );
        assert_eq!(e.results[3].next_ok, Some(m(120)));
        assert!(e.results[1].rework_at == Some(m(240)));
        assert!(!e.results[7].dupe && e.results[7].invalid.is_none());
    }

    #[test]
    fn jock_white_rework_edges() {
        // Once per band and mode each hour. The same station a few minutes into
        // the next hour counts: the VHF five-minute wait does not apply.
        let d = def("nzart-jwmfd");
        assert_eq!(d.rework.bridge_minutes, 0);
        let start = Utc.with_ymd_and_hms(2027, 2, 27, 2, 0, 0).unwrap();
        let mut s = setup("nzart-jwmfd", start);
        s.station.callsign = "ZL2ZZZ".into();
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            hf(1, m(1), "ZL2AAA", "80m", "PH", "25"),
            hf(2, m(59), "ZL2AAA", "80m", "PH", "25"),
            hf(3, m(60), "ZL2AAA", "80m", "PH", "25"),
            hf(4, m(56), "ZL3BBB", "40m", "CW", "30"),
            hf(5, m(60), "ZL3BBB", "40m", "CW", "30"), // 4 minutes later, next hour
        ];
        let e = evaluate(&d, &s, &qsos);
        assert_eq!(dupe_of(&e), vec![false, true, false, false, false]);
        assert_eq!(e.results[1].next_ok, Some(m(60)));
        assert!(e.results[4].points > 0.0 && e.results[4].warning.is_none());
    }

    #[test]
    fn sangster_rework_edges() {
        // Once per station in each half hour, on 80 m CW. Four minutes into the
        // next half hour counts.
        let d = def("nzart-sangster");
        let start = Utc.with_ymd_and_hms(2027, 5, 15, 8, 0, 0).unwrap();
        let mut s = setup("nzart-sangster", start);
        s.station.callsign = "ZL2ZZZ".into();
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            hf(1, m(1), "ZL1AAA", "80m", "CW", "05"),
            hf(2, m(29), "ZL1AAA", "80m", "CW", "05"),
            hf(3, m(30), "ZL1AAA", "80m", "CW", "05"),
            hf(4, m(26), "ZL3BBB", "80m", "CW", "30"),
            hf(5, m(30), "ZL3BBB", "80m", "CW", "30"),
            hf(6, m(2), "ZL1AAA", "40m", "CW", "05"),
        ];
        let e = evaluate(&d, &s, &qsos);
        assert_eq!(dupe_of(&e), vec![false, true, false, false, false, false]);
        assert_eq!(e.results[1].next_ok, Some(m(30)));
        assert!(e.results[4].points > 0.0);
        assert!(e.results[5].invalid.is_some());
    }

    #[test]
    fn memorial_rework_edges() {
        // Once per mode in each hour, on 80 m. A different band is not a contact.
        // A few minutes into the next hour counts, and the prefix is not new again.
        let d = def("nzart-memorial");
        let start = Utc.with_ymd_and_hms(2027, 7, 3, 8, 0, 0).unwrap();
        let mut s = setup("nzart-memorial", start);
        s.station.callsign = "ZL2ZZZ".into();
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            qso(1, m(1), "ZL1AAA", "80m", "PH"),
            qso(2, m(59), "ZL1AAA", "80m", "PH"),
            qso(3, m(60), "ZL1AAA", "80m", "PH"),
            qso(4, m(56), "ZL2BBB", "80m", "CW"),
            qso(5, m(60), "ZL2BBB", "80m", "CW"),
            qso(6, m(2), "ZL1AAA", "40m", "PH"),
        ];
        let e = evaluate(&d, &s, &qsos);
        assert_eq!(dupe_of(&e), vec![false, true, false, false, false, false]);
        assert_eq!(e.results[1].next_ok, Some(m(60)));
        assert!(!e.results[2].new_mult && e.results[2].points > 0.0);
        assert!(e.results[4].points > 0.0);
        assert!(e.results[5].invalid.is_some());
    }

    #[test]
    fn vk_shires_rework_edges() {
        // Once per band and mode in each 4-hour slot. The same shire on another
        // band is a new contact and a new multiplier. A rover's next contact
        // from a new shire is clear at exactly 5 minutes.
        let d = shires_with_list("shires-edges");
        let start = Utc.with_ymd_and_hms(2026, 6, 6, 0, 0, 0).unwrap();
        let s = setup("wia-vkshires", start);
        let m = |n| start + Duration::minutes(n);
        let qsos = vec![
            shire_qso(1, m(10), "VK4ABC", "40m", "PH", "BU4"),
            shire_qso(2, m(239), "VK4ABC", "40m", "PH", "BU4"),
            shire_qso(3, m(240), "VK4ABC", "40m", "PH", "BU4"),
            shire_qso(4, m(20), "VK4ABC", "80m", "PH", "BU4"),
            shire_qso(5, m(236), "VK2XYZ", "20m", "CW", "AD5"),
            shire_qso(6, m(240), "VK2XYZ", "20m", "CW", "AD5"),
        ];
        let e = evaluate(&d, &s, &qsos);
        assert_eq!(dupe_of(&e), vec![false, true, false, false, false, false]);
        assert_eq!(e.results[1].next_ok, Some(m(240)));
        assert!(!e.results[2].new_mult && e.results[2].points > 0.0);
        assert!(e.results[3].new_mult);
        assert!(!e.results[5].new_mult && e.results[5].points > 0.0);

        let mut rover = setup("wia-vkshires", start);
        rover
            .categories
            .insert("CATEGORY-STATION".into(), "ROVER".into());
        let from = |id, t, sent: &str| {
            let mut q = shire_qso(id, t, "VK5XYZ", "40m", "PH", "AD5");
            q.sent_exch = sent.into();
            q
        };
        let early = evaluate(&d, &rover, &[from(1, m(10), "BU4"), from(2, m(14), "BN4")]);
        assert!(!early.results[1].dupe);
        assert_eq!(
            early.results[1].warning.as_deref(),
            Some("Less than 5 minutes after the last contact from BU4")
        );
        let exact = evaluate(&d, &rover, &[from(1, m(10), "BU4"), from(2, m(15), "BN4")]);
        assert!(!exact.results[1].dupe && exact.results[1].warning.is_none());
    }

    #[test]
    fn generic_and_general_count_every_repeat() {
        let start = Utc.with_ymd_and_hms(2026, 6, 1, 0, 0, 0).unwrap();
        let mut s = setup("generic", start);
        s.generic.bands = vec!["80m".into(), "40m".into()];
        let d = def("generic").prepare(&s);
        let t = start + Duration::minutes(10);
        let qsos = vec![
            qso(1, t, "VK2ABC", "80m", "PH"),
            qso(2, t + Duration::minutes(1), "VK2ABC", "80m", "PH"),
            qso(3, t + Duration::minutes(2), "VK2ABC", "40m", "CW"),
            qso(4, t + Duration::hours(5), "VK2ABC", "80m", "PH"),
        ];
        let e = evaluate(&d, &s, &qsos);
        assert!(e.results.iter().all(|r| !r.dupe && r.invalid.is_none()));
        assert_eq!(e.score.qsos, 4);

        let d = def("general");
        let s = setup("general", start);
        let qsos = vec![
            qso(1, start, "JA1ABC", "20m", "FT8"),
            qso(2, start + Duration::minutes(1), "JA1ABC", "20m", "FT8"),
            qso(3, start + Duration::minutes(2), "JA1ABC", "40m", "FT8"),
        ];
        let e = evaluate(&d, &s, &qsos);
        assert!(e.results.iter().all(|r| !r.dupe && r.points == 0.0));
        assert_eq!(e.score.qsos, 3);
    }

    #[test]
    fn nzart_microwave_repeat_contacts() {
        // Same clause 8 cases on the lowest microwave band, on bands above
        // 2.4 GHz (8-character locators), and on 241 GHz.
        let d = def("nzart-vhf-microwave");
        let start = Utc.with_ymd_and_hms(2026, 10, 3, 4, 0, 0).unwrap();
        let s = setup("nzart-vhf-microwave", start);
        let m = |n| start + Duration::minutes(n);
        let hi = |id, t, call: &str, band: &str| {
            let mut q = nz_qso(id, t, call, band, "PH", "RF73jb12");
            q.sent_locator = "RF73hc34".into();
            q
        };
        let qsos = vec![
            nz_qso(1, m(10), "ZL1AAA", "33cm", "PH", "RF73jb"),
            nz_qso(2, m(12), "ZL1AAA", "33cm", "PH", "RF73jb"), // same band, same hour
            hi(3, m(14), "ZL1AAA", "241G"),                     // other band, top of the contest
            hi(4, m(56), "ZL3CCC", "10G"),
            hi(5, m(60), "ZL3CCC", "10G"), // 4 min later, next hour, nobody else
            hi(6, m(57), "ZL4DDD", "47G"),
            hi(7, m(59), "ZL5EEE", "47G"), // someone else on 47 GHz
            hi(8, m(61), "ZL4DDD", "47G"), // 4 min later, next hour, after ZL5EEE
            hi(9, m(115), "ZL6FFF", "134G"),
            hi(10, m(120), "ZL6FFF", "134G"), // exactly 5 min, next hour
        ];
        let e = evaluate(&d, &s, &qsos);
        assert_eq!(
            dupe_of(&e),
            vec![
                false, true, false, false, true, false, false, false, false, false
            ]
        );
        assert_eq!(e.results[1].next_ok, Some(m(60)));
        assert_eq!(e.results[4].next_ok, Some(m(61)));
        // Four minutes before the hour: workable again five minutes after the contact.
        assert_eq!(e.results[3].rework_at, Some(m(61)));
        assert!(
            e.results[2].points > 0.0 && e.results[7].points > 0.0 && e.results[9].points > 0.0
        );
        assert!(e.results[2].warning.is_none() && e.results[9].warning.is_none());
    }

}
