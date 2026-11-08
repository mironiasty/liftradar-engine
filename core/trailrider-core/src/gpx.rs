//! Reading a GPX file: its points, and what can be said of the whole (web/src/core/gpx.ts).

use crate::model::Activity;
use jiff::{Timestamp, civil::DateTime, tz::TimeZone};
use quick_xml::XmlVersion;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use serde::Serialize;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpxTrack {
    pub file_name: String,
    pub point_count: usize,
    pub distance_m: f64,
    /// None when the file has no usable timestamps.
    pub duration_s: Option<f64>,
    /// None when the file has no elevation data.
    pub descent_m: Option<f64>,
    /// None when the file doesn't name a recognised activity.
    pub activity: Option<Activity>,
    /// Every point, in the file's order, for the animation.
    #[serde(skip)]
    pub points: Vec<TrackPoint>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackPoint {
    pub lat: f64,
    pub lon: f64,
    /// Metres, None when the point has none.
    pub ele: Option<f64>,
    /// Unix seconds, None when the point has none.
    pub time: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpxError(pub &'static str);

impl fmt::Display for GpxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for GpxError {}

const EARTH_RADIUS_M: f64 = 6_371_000.0;
/// Ignores GPS elevation noise smaller than this when summing descent.
const DESCENT_NOISE_M: f64 = 3.0;

const NOT_GPX: GpxError = GpxError("not a GPX document");

/// One `<trkpt>` or `<rtept>` as the file has it, before its text is read as numbers.
#[derive(Default)]
struct RawPoint {
    lat: Option<String>,
    lon: Option<String>,
    /// The text of its first `<ele>` and `<time>`, anywhere inside it.
    ele: Option<String>,
    time: Option<String>,
}

/// Where the reader is: inside which point, and which of its first `<ele>`/`<time>` it is reading.
#[derive(Clone, Copy, PartialEq)]
enum Field {
    Ele,
    Time,
    Type,
}

/// Reads a GPX file. `tz` reads times written without an offset, as a browser reads them in its own zone.
pub fn parse_gpx(text: &str, file_name: &str, tz: &TimeZone) -> Result<GpxTrack, GpxError> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().check_end_names = true;

    let (mut trkpts, mut rtepts) = (Vec::new(), Vec::new());
    let mut type_text: Option<String> = None;
    // The point being read (and whether it is a trkpt), how deep inside it, and the field being read.
    let mut current: Option<(RawPoint, bool)> = None;
    let mut point_depth = 0usize;
    let mut reading: Option<(Field, usize, String)> = None; // field, its depth, its text so far
    let mut depth = 0usize;
    let mut root_seen = false;

    loop {
        match reader.read_event().map_err(|_| NOT_GPX)? {
            Event::Start(e) => {
                let name = e.local_name();
                let local = name.as_ref();
                if depth == 0 {
                    if root_seen || local != "gpx" {
                        return Err(NOT_GPX);
                    }
                    root_seen = true;
                }
                depth += 1;
                start(&e, local, depth, &mut current, &mut point_depth, &mut reading, &type_text)?;
            }
            Event::Empty(e) => {
                let name = e.local_name();
                let local = name.as_ref();
                if depth == 0 {
                    if root_seen || local != "gpx" {
                        return Err(NOT_GPX);
                    }
                    root_seen = true;
                }
                // An empty element opens and closes at once: a point with no fields, an empty field.
                depth += 1;
                start(&e, local, depth, &mut current, &mut point_depth, &mut reading, &type_text)?;
                end(depth, &mut current, point_depth, &mut reading, &mut trkpts, &mut rtepts, &mut type_text);
                depth -= 1;
            }
            Event::End(_) => {
                end(depth, &mut current, point_depth, &mut reading, &mut trkpts, &mut rtepts, &mut type_text);
                depth -= 1;
            }
            Event::Text(t) => {
                if depth == 0 {
                    // Only whitespace may stand outside the root.
                    if !t.xml10_content().chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r')) {
                        return Err(NOT_GPX);
                    }
                } else if let Some((_, _, s)) = reading.as_mut() {
                    s.push_str(&t.xml10_content());
                }
            }
            Event::GeneralRef(r) => {
                if let Some((_, _, s)) = reading.as_mut() {
                    s.push_str(&resolve_ref(&r.xml10_content())?);
                } else if resolve_ref(&r.xml10_content()).is_err() {
                    return Err(NOT_GPX);
                }
            }
            Event::CData(c) => {
                if depth == 0 {
                    return Err(NOT_GPX);
                }
                if let Some((_, _, s)) = reading.as_mut() {
                    s.push_str(&c.xml10_content());
                }
            }
            Event::Eof => break,
            Event::Decl(_) | Event::Comment(_) | Event::PI(_) | Event::DocType(_) => {}
        }
    }
    if !root_seen || depth != 0 {
        return Err(NOT_GPX);
    }

    let raw = if trkpts.is_empty() { rtepts } else { trkpts };
    let points: Vec<TrackPoint> = raw
        .into_iter()
        .filter_map(|p| {
            let lat = js_number(p.lat.as_deref()?)?;
            let lon = js_number(p.lon.as_deref()?)?;
            if !lat.is_finite() || !lon.is_finite() {
                return None;
            }
            Some(TrackPoint { lat, lon, ele: child_number(p.ele.as_deref()), time: child_time(p.time.as_deref(), tz) })
        })
        .collect();
    if points.len() < 2 {
        return Err(GpxError("no track points"));
    }

    Ok(GpxTrack {
        file_name: file_name.to_owned(),
        point_count: points.len(),
        distance_m: distance(&points),
        duration_s: duration(&points),
        descent_m: descent(&points),
        activity: detect_activity(type_text.as_deref().unwrap_or("")),
        points,
    })
}

/// An element opens, at `depth`.
fn start(
    e: &quick_xml::events::BytesStart,
    local: &str,
    depth: usize,
    current: &mut Option<(RawPoint, bool)>,
    point_depth: &mut usize,
    reading: &mut Option<(Field, usize, String)>,
    type_text: &Option<String>,
) -> Result<(), GpxError> {
    if reading.is_some() {
        return Ok(()); // text of everything inside a field counts as the field's (textContent)
    }
    let is_point = local == "trkpt" || local == "rtept";
    if is_point && current.is_none() {
        let mut point = RawPoint::default();
        for attr in e.attributes() {
            let attr = attr.map_err(|_| NOT_GPX)?;
            let value = attr.normalized_value(XmlVersion::Implicit1_0).map_err(|_| NOT_GPX)?.into_owned();
            match attr.key.local_name().as_ref() {
                "lat" if attr.key.prefix().is_none() => point.lat = Some(value),
                "lon" if attr.key.prefix().is_none() => point.lon = Some(value),
                _ => {}
            }
        }
        *current = Some((point, local == "trkpt"));
        *point_depth = depth;
        return Ok(());
    }
    if is_point {
        // A point inside a point: the browser lists both. Rare enough to treat the file as broken.
        return Err(NOT_GPX);
    }
    if let Some((point, _)) = current.as_ref() {
        let field = match local {
            "ele" if point.ele.is_none() => Some(Field::Ele),
            "time" if point.time.is_none() => Some(Field::Time),
            _ => None,
        };
        if let Some(field) = field {
            *reading = Some((field, depth, String::new()));
            return Ok(());
        }
    }
    if local == "type" && type_text.is_none() {
        *reading = Some((Field::Type, depth, String::new()));
    }
    Ok(())
}

/// The element at `depth` closes.
fn end(
    depth: usize,
    current: &mut Option<(RawPoint, bool)>,
    point_depth: usize,
    reading: &mut Option<(Field, usize, String)>,
    trkpts: &mut Vec<RawPoint>,
    rtepts: &mut Vec<RawPoint>,
    type_text: &mut Option<String>,
) {
    if reading.as_ref().is_some_and(|(_, d, _)| *d == depth) {
        let (field, _, text) = reading.take().unwrap();
        match (field, current.as_mut()) {
            (Field::Ele, Some((p, _))) => p.ele = Some(text),
            (Field::Time, Some((p, _))) => p.time = Some(text),
            (Field::Type, _) => *type_text = Some(text),
            _ => {}
        }
        return;
    }
    if reading.is_none() && current.is_some() && depth == point_depth {
        let (point, trk) = current.take().unwrap();
        if trk { trkpts.push(point) } else { rtepts.push(point) }
    }
}

/// `&amp;`, `&#38;` and the like; any other entity is an error, as in the browser.
fn resolve_ref(name: &str) -> Result<String, GpxError> {
    let c = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        _ => {
            let code = if let Some(hex) = name.strip_prefix("#x") {
                u32::from_str_radix(hex, 16).ok()
            } else if let Some(dec) = name.strip_prefix('#') {
                dec.parse().ok()
            } else {
                None
            };
            code.and_then(char::from_u32).ok_or(NOT_GPX)?
        }
    };
    Ok(c.to_string())
}

/// Maps a GPX `<type>` value, as written by Strava, Garmin and others.
pub fn detect_activity(kind: &str) -> Option<Activity> {
    let t = kind.trim().to_lowercase();
    match t.as_str() {
        "" => None,
        "1" => Some(Activity::Bike), // Strava's numeric activity ids
        "9" => Some(Activity::Run),
        _ if t.contains("snowboard") => Some(Activity::Board),
        _ if t.contains("ski") => Some(Activity::Ski),
        _ if t.contains("rid") || t.contains("cycl") || t.contains("bik") => Some(Activity::Bike),
        _ if t.contains("run") || t.contains("jog") => Some(Activity::Run),
        _ => None,
    }
}

/// JavaScript's `Number(text)`: blank is 0, and 0x/0o/0b are read; None where it gives NaN.
fn js_number(text: &str) -> Option<f64> {
    let t = text.trim();
    if t.is_empty() {
        return Some(0.0);
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(digits) = t.strip_prefix(prefix) {
            return u64::from_str_radix(digits, radix).ok().map(|v| v as f64);
        }
    }
    // Rust also reads "inf" and "nan", which JavaScript doesn't; neither is finite, so neither counts.
    let ok = t.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'))
        || t.trim_start_matches(['+', '-']) == "Infinity";
    if !ok {
        return None;
    }
    t.replace("Infinity", "inf").parse().ok()
}

fn child_number(text: Option<&str>) -> Option<f64> {
    let text = text?.trim();
    if text.is_empty() {
        return None;
    }
    js_number(text).filter(|v| v.is_finite())
}

/// `Date.parse` of an ISO time, in seconds: with an offset as written, without one in `tz`.
fn child_time(text: Option<&str>, tz: &TimeZone) -> Option<f64> {
    let text = text?.trim();
    if text.is_empty() {
        return None;
    }
    let at = match text.parse::<Timestamp>() {
        Ok(at) => at,
        Err(_) if text.len() == 10 => {
            // A date alone is midnight UTC.
            let date: jiff::civil::Date = text.parse().ok()?;
            date.to_zoned(TimeZone::UTC).ok()?.timestamp()
        }
        Err(_) => text.parse::<DateTime>().ok()?.to_zoned(tz.clone()).ok()?.timestamp(),
    };
    Some(at.as_millisecond() as f64 / 1000.0)
}

fn distance(points: &[TrackPoint]) -> f64 {
    points.windows(2).map(|w| haversine(&w[0], &w[1])).sum::<f64>()
}

pub(crate) fn haversine(a: &TrackPoint, b: &TrackPoint) -> f64 {
    haversine_deg(a.lat, a.lon, b.lat, b.lon)
}

pub(crate) fn haversine_deg(a_lat: f64, a_lon: f64, b_lat: f64, b_lon: f64) -> f64 {
    let rad = std::f64::consts::PI / 180.0;
    let d_lat = (b_lat - a_lat) * rad;
    let d_lon = (b_lon - a_lon) * rad;
    let h = (d_lat / 2.0).sin().powi(2) + (a_lat * rad).cos() * (b_lat * rad).cos() * (d_lon / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * h.sqrt().asin()
}

fn duration(points: &[TrackPoint]) -> Option<f64> {
    let times: Vec<f64> = points.iter().filter_map(|p| p.time).collect();
    if times.len() < 2 {
        return None;
    }
    let seconds = times[times.len() - 1] - times[0];
    (seconds > 0.0).then_some(seconds)
}

fn descent(points: &[TrackPoint]) -> Option<f64> {
    let elevations: Vec<f64> = points.iter().filter_map(|p| p.ele).collect();
    if elevations.len() < 2 {
        return None;
    }
    let mut reference = elevations[0];
    let mut total = 0.0;
    for ele in elevations {
        if ele < reference - DESCENT_NOISE_M {
            total += reference - ele;
            reference = ele;
        } else if ele > reference + DESCENT_NOISE_M {
            reference = ele;
        }
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = r#"<?xml version="1.0"?><gpx xmlns="http://www.topografix.com/GPX/1/1"><trk><trkseg>"#;

    fn parse(body: &str) -> Result<GpxTrack, GpxError> {
        parse_gpx(&format!("{HEAD}{body}</trkseg></trk></gpx>"), "t.gpx", &TimeZone::UTC)
    }

    #[test]
    fn reads_numbers_as_javascript_does() {
        assert_eq!(js_number(""), Some(0.0));
        assert_eq!(js_number(" 0x1A "), Some(26.0));
        assert_eq!(js_number("1e3"), Some(1000.0));
        assert_eq!(js_number(".5"), Some(0.5));
        assert_eq!(js_number("12abc"), None);
        assert_eq!(js_number("inf"), None);
        assert_eq!(js_number("-Infinity"), Some(f64::NEG_INFINITY));
    }

    #[test]
    fn skips_points_without_a_position_and_keeps_missing_fields_empty() {
        let t = parse(
            r#"<trkpt lat="49.2" lon="19.9"><ele>1000</ele><time>2026-02-14T09:00:00Z</time></trkpt>
               <trkpt lat="x" lon="19.9"/>
               <trkpt lat="49.3" lon="19.9"><ele> </ele><time>soon</time></trkpt>
               <trkpt lon="19.9"/>"#,
        )
        .unwrap();
        assert_eq!(t.point_count, 2);
        assert_eq!(t.points[1].ele, None);
        assert_eq!(t.points[1].time, None);
        assert_eq!(t.points[0].time, Some(1_771_059_600.0));
    }

    #[test]
    fn reads_times_without_an_offset_in_the_zone_given() {
        let tz = TimeZone::get("Europe/Warsaw").unwrap();
        assert_eq!(child_time(Some("2026-02-14T10:00:00"), &tz), Some(1_771_059_600.0));
        assert_eq!(child_time(Some("2026-02-14T10:00:00.250+01:00"), &tz), Some(1_771_059_600.25));
        assert_eq!(child_time(Some("2026-02-14"), &tz), Some(1_771_027_200.0));
    }

    #[test]
    fn falls_back_to_route_points_and_reads_the_type() {
        let t = parse_gpx(
            r#"<gpx><rte><type> Ride </type><rtept lat="1" lon="2"/><rtept lat="1.1" lon="2"/></rte></gpx>"#,
            "r.gpx",
            &TimeZone::UTC,
        )
        .unwrap();
        assert_eq!(t.point_count, 2);
        assert_eq!(t.activity, Some(Activity::Bike));
    }

    #[test]
    fn rejects_what_is_not_gpx() {
        let no = |s: &str| parse_gpx(s, "x", &TimeZone::UTC).unwrap_err();
        assert_eq!(no("to nie jest plik GPX"), NOT_GPX);
        assert_eq!(no("<kml><trkpt lat='1' lon='1'/></kml>"), NOT_GPX);
        assert_eq!(no("<gpx><trk></gpx>"), NOT_GPX);
        assert_eq!(no("<gpx>&nbsp;</gpx>"), NOT_GPX);
        assert_eq!(no("<gpx><trkpt lat='1' lon='1'/></gpx>"), GpxError("no track points"));
    }
}
