//! F5LEN's worldwide tropospheric forecast (average refractive index), drawn
//! over the rotator map. https://tropo.f5len.org/WW/

use chrono::{NaiveDate, NaiveDateTime, TimeZone, Utc};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const SOURCE: &str = "https://tropo.f5len.org/WW/";
/// F5LEN recomputes the forecast four times a day, reusing the file names.
const KEEP: Duration = Duration::from_secs(60 * 60);

/// One forecast time on offer.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Step {
    pub file: String,
    /// Valid time, UTC, as RFC 3339.
    pub time: String,
}

#[derive(Default)]
pub struct Tropo {
    grids: Mutex<HashMap<String, (Instant, Arc<Vec<u8>>)>>,
}

impl Tropo {
    pub async fn steps(&self) -> Result<Vec<Step>, String> {
        let page = fetch(SOURCE).await?;
        let steps = parse_steps(&String::from_utf8_lossy(&page));
        if steps.is_empty() {
            return Err("The tropo forecast page has no forecasts listed.".into());
        }
        Ok(steps)
    }

    /// A forecast grid, as little-endian f32: width, height, longitude and
    /// latitude of the first cell's centre, cell width and height in degrees,
    /// then the values row by row from the north.
    pub async fn grid(&self, file: &str) -> Result<Arc<Vec<u8>>, String> {
        if !is_step_file(file) {
            return Err(format!("{file} is not a tropo forecast file."));
        }
        if let Some((at, g)) = self.grids.lock().unwrap().get(file)
            && at.elapsed() < KEEP
        {
            return Ok(Arc::clone(g));
        }
        let tiff = fetch(&format!("{SOURCE}images/{file}")).await?;
        let grid = Arc::new(parse_tiff(&tiff)?);
        self.grids.lock().unwrap().insert(file.to_string(), (Instant::now(), Arc::clone(&grid)));
        Ok(grid)
    }
}

async fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let fail = |e: reqwest::Error| format!("Downloading the tropo forecast failed: {e}");
    let bytes = reqwest::Client::new()
        .get(url)
        .header("User-Agent", format!("OpenVKCL/{}", crate::commands::VERSION))
        .timeout(Duration::from_secs(60))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(fail)?
        .bytes()
        .await
        .map_err(fail)?;
    Ok(bytes.to_vec())
}

/// `wwDD-HH.tif`
fn is_step_file(file: &str) -> bool {
    let b = file.as_bytes();
    b.len() == 11
        && file.starts_with("ww")
        && file.ends_with(".tif")
        && b[2..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5..7].iter().all(u8::is_ascii_digit)
}

/// The forecast menu on the page: `<option value="ww22-03.tif">22-12-2026 at 03h UTC</option>`.
fn parse_steps(page: &str) -> Vec<Step> {
    let Some(start) = page.find(r#"<select id="prev""#) else { return Vec::new() };
    let menu = &page[start..];
    let menu = &menu[..menu.find("</select>").unwrap_or(menu.len())];
    menu.split("<option value=\"")
        .skip(1)
        .filter_map(|opt| {
            let (file, rest) = opt.split_once("\">")?;
            let label = rest.split('<').next()?.trim();
            if !is_step_file(file) {
                return None;
            }
            let (date, hour) = label.trim_end_matches("h UTC").split_once(" at ")?;
            let date = NaiveDate::parse_from_str(date, "%d-%m-%Y").ok()?;
            let time: NaiveDateTime = date.and_hms_opt(hour.parse().ok()?, 0, 0)?;
            Some(Step { file: file.to_string(), time: Utc.from_utc_datetime(&time).to_rfc3339() })
        })
        .collect()
}

/// Reads F5LEN's GeoTIFF: one band of uncompressed 32-bit floats on a
/// latitude/longitude grid.
fn parse_tiff(b: &[u8]) -> Result<Vec<u8>, String> {
    let bad = |what: &str| format!("The tropo forecast file is not in the expected form ({what}).");
    let le = match b.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return Err(bad("not a TIFF")),
    };
    let u16_at = |o: usize| b.get(o..o + 2).map(|s| if le { u16::from_le_bytes([s[0], s[1]]) } else { u16::from_be_bytes([s[0], s[1]]) });
    let u32_at = |o: usize| {
        b.get(o..o + 4).map(|s| {
            let a = [s[0], s[1], s[2], s[3]];
            if le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) }
        })
    };
    let f64_at = |o: usize| {
        b.get(o..o + 8).map(|s| {
            let a: [u8; 8] = s.try_into().unwrap();
            if le { f64::from_le_bytes(a) } else { f64::from_be_bytes(a) }
        })
    };

    let ifd = u32_at(4).ok_or_else(|| bad("no directory"))? as usize;
    let count = u16_at(ifd).ok_or_else(|| bad("no directory"))? as usize;
    let mut tags: HashMap<u16, Vec<f64>> = HashMap::new();
    for i in 0..count {
        let e = ifd + 2 + i * 12;
        let (Some(tag), Some(kind), Some(n)) = (u16_at(e), u16_at(e + 2), u32_at(e + 4)) else {
            return Err(bad("short directory"));
        };
        let n = n as usize;
        let size = match kind {
            3 => 2,
            4 => 4,
            12 => 8,
            _ => continue,
        };
        let at = if n * size <= 4 { e + 8 } else { u32_at(e + 8).ok_or_else(|| bad("short directory"))? as usize };
        let values: Option<Vec<f64>> = (0..n)
            .map(|k| match kind {
                3 => u16_at(at + k * 2).map(f64::from),
                4 => u32_at(at + k * 4).map(f64::from),
                _ => f64_at(at + k * 8),
            })
            .collect();
        tags.insert(tag, values.ok_or_else(|| bad("short tag"))?);
    }
    let one = |tag: u16| tags.get(&tag).and_then(|v| v.first().copied());
    if one(259).unwrap_or(1.0) != 1.0 || one(258) != Some(32.0) || one(339) != Some(3.0) || one(277).unwrap_or(1.0) != 1.0 {
        return Err(bad("not uncompressed 32-bit floats"));
    }
    let (w, h) = match (one(256), one(257)) {
        (Some(w), Some(h)) => (w as usize, h as usize),
        _ => return Err(bad("no size")),
    };
    let (scale, tie) = match (tags.get(&33550), tags.get(&33922)) {
        (Some(s), Some(t)) if s.len() >= 2 && t.len() >= 6 => (s, t),
        _ => return Err(bad("no georeference")),
    };
    let (offsets, lengths) = match (tags.get(&273), tags.get(&279)) {
        (Some(o), Some(l)) if o.len() == l.len() => (o, l),
        _ => return Err(bad("no strips")),
    };

    let mut raw = Vec::with_capacity(w * h * 4);
    for (&o, &l) in offsets.iter().zip(lengths) {
        raw.extend_from_slice(b.get(o as usize..(o + l) as usize).ok_or_else(|| bad("short data"))?);
    }
    if raw.len() < w * h * 4 {
        return Err(bad("short data"));
    }

    let header = [w as f32, h as f32, (tie[3] + scale[0] / 2.0) as f32, (tie[4] - scale[1] / 2.0) as f32, scale[0] as f32, scale[1] as f32];
    let mut out = Vec::with_capacity((header.len() + w * h) * 4);
    for v in header {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for s in raw[..w * h * 4].chunks_exact(4) {
        let a = [s[0], s[1], s[2], s[3]];
        out.extend_from_slice(&(if le { f32::from_le_bytes(a) } else { f32::from_be_bytes(a) }).to_le_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_from_page() {
        let page = r#"<select id="prev" onchange="x">
            <option value="null">— Forecasts —</option>
            <option value="ww22-00.tif">22-12-2026 at 00h UTC</option>
            <option value="ww22-03.tif">22-12-2026 at 03h UTC</option>
            </select><select id="arch"><option value="ww01-00.tif">01-12-2026 at 00h UTC</option></select>"#;
        assert_eq!(
            parse_steps(page),
            vec![
                Step { file: "ww22-00.tif".into(), time: "2026-12-22T00:00:00+00:00".into() },
                Step { file: "ww22-03.tif".into(), time: "2026-12-22T03:00:00+00:00".into() },
            ]
        );
        assert!(is_step_file("ww22-03.tif"));
        assert!(!is_step_file("../etc/passwd"));
        assert!(!is_step_file("ww22-03.tiff"));
    }

    #[test]
    fn tiff_grid() {
        // A 2 x 1 little-endian float TIFF on a 0.25-degree grid.
        let mut b = b"II*\0".to_vec();
        b.extend_from_slice(&8u32.to_le_bytes());
        let entries: Vec<(u16, u16, u32, u32)> = vec![
            (256, 3, 1, 2),
            (257, 3, 1, 1),
            (258, 3, 1, 32),
            (259, 3, 1, 1),
            (273, 4, 1, 0),
            (279, 4, 1, 8),
            (339, 3, 1, 3),
            (33550, 12, 3, 0),
            (33922, 12, 6, 0),
        ];
        let dir_len = 2 + entries.len() * 12 + 4;
        let scale_at = 8 + dir_len;
        let tie_at = scale_at + 24;
        let data_at = tie_at + 48;
        b.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        for (tag, kind, n, v) in entries {
            let v = match tag {
                273 => data_at as u32,
                33550 => scale_at as u32,
                33922 => tie_at as u32,
                _ => v,
            };
            b.extend_from_slice(&tag.to_le_bytes());
            b.extend_from_slice(&kind.to_le_bytes());
            b.extend_from_slice(&n.to_le_bytes());
            if kind == 3 {
                b.extend_from_slice(&(v as u16).to_le_bytes());
                b.extend_from_slice(&[0, 0]);
            } else {
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        b.extend_from_slice(&0u32.to_le_bytes());
        for v in [0.25f64, 0.25, 0.0, 0.0, 0.0, 0.0, -180.125, 70.125, 0.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for v in [42.5f32, 61.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        let out = parse_tiff(&b).unwrap();
        let f: Vec<f32> = out.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        assert_eq!(f, vec![2.0, 1.0, -180.0, 70.0, 0.25, 0.25, 42.5, 61.0]);
        assert!(parse_tiff(b"nope").is_err());
    }
}
