//! `read_gpx` holds to shared/fixtures/core: what the phones show of each file is what the web app shows.

use serde_json::Value;
use trailrider_ffi::{CoreError, read_gpx};

const SHARED: &str = "../../shared";

fn json(path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("{SHARED}/{path}")).expect(path)).expect(path)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs())
}

#[test]
fn reads_every_file_as_the_fixtures_have_it() {
    let manifest = json("fixtures/core/manifest.json");
    let zone = manifest["timeZone"].as_str().expect("timeZone").to_owned();
    for case in manifest["cases"].as_array().expect("cases") {
        let file = case["file"].as_str().expect("file");
        let name = file.rsplit('/').next().expect("a name");
        let want = json(&format!("fixtures/core/{}/gpx.json", name.trim_end_matches(".gpx")));
        let text = std::fs::read(format!("{SHARED}/{file}")).expect(file);
        match read_gpx(text, name.to_owned(), zone.clone()) {
            Err(CoreError::Gpx { detail }) => assert_eq!(Some(detail.as_str()), want["message"].as_str(), "{file}"),
            Err(other) => panic!("{file}: {other}"),
            Ok(got) => {
                assert_eq!(Some(got.file_name.as_str()), want["fileName"].as_str(), "{file}");
                assert_eq!(Some(u64::from(got.point_count)), want["pointCount"].as_u64(), "{file}");
                assert!(close(got.distance_m, want["distanceM"].as_f64().expect("distanceM")), "{file}");
                assert_eq!(got.duration_s, want["durationS"].as_f64(), "{file}");
                match (got.descent_m, want["descentM"].as_f64()) {
                    (Some(a), Some(b)) => assert!(close(a, b), "{file}"),
                    (a, b) => assert_eq!(a, b, "{file}"),
                }
                assert_eq!(got.activity.as_deref(), want["activity"].as_str(), "{file}");
                let kept = json(&format!("fixtures/core/{}/file.json", name.trim_end_matches(".gpx")));
                assert_eq!(Some(got.id.as_str()), kept["id"].as_str(), "{file}: id");
                assert_eq!(got.started_at_ms, kept["startedAt"].as_f64(), "{file}: startedAt");
                let outline: Vec<f64> =
                    kept["outline"].as_array().expect("outline").iter().flat_map(|p| [p[0].as_f64(), p[1].as_f64()]).flatten().collect();
                assert_eq!(got.outline, outline, "{file}: outline");
            }
        }
    }
}

#[test]
fn rejects_what_is_not_a_track() {
    for text in [
        "<kml><Placemark/></kml>",
        "<gpx><trk><trkseg/></trk></gpx>",
        "<gpx><trk><trkseg><trkpt lat=\"1\" lon=\"2\"/></trkseg></trk></gpx>",
    ] {
        assert!(matches!(read_gpx(text.as_bytes().to_vec(), "x.gpx".to_owned(), "UTC".to_owned()), Err(CoreError::Gpx { .. })), "{text}");
    }
}

/// A file that isn't text at all, such as a video picked by mistake, is turned down, not a crash.
#[test]
fn rejects_a_file_that_is_not_text() {
    let video: Vec<u8> = (0..1_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    assert!(matches!(read_gpx(video, "film.mp4".to_owned(), "UTC".to_owned()), Err(CoreError::Gpx { .. })));
}

fn read(text: &str) -> trailrider_ffi::GpxSummary {
    read_gpx(text.as_bytes().to_vec(), "t.gpx".to_owned(), "UTC".to_owned()).expect(text)
}

#[test]
fn falls_back_to_route_points() {
    let got =
        read(r#"<gpx xmlns="http://www.topografix.com/GPX/1/1"><rte><rtept lat="50" lon="20"/><rtept lat="50.01" lon="20"/></rte></gpx>"#);
    assert_eq!(got.distance_m.round(), 1112.0);
}

#[test]
fn reads_fractional_timestamps() {
    let got = read(
        r#"<gpx><trk><trkseg>
        <trkpt lat="1" lon="2"><time>2026-01-01T10:00:00.500Z</time></trkpt>
        <trkpt lat="1.1" lon="2"><time>2026-01-01T10:01:00.500Z</time></trkpt>
        </trkseg></trk></gpx>"#,
    );
    assert_eq!(got.duration_s, Some(60.0));
}

/// The names Strava, Garmin and others write in `<type>`, as the phones get them.
#[test]
fn names_the_sport() {
    let cases = [
        ("alpine_skiing", Some("ski")),
        ("AlpineSki", Some("ski")),
        ("Snowboard", Some("board")),
        ("snowboarding", Some("board")),
        ("Ride", Some("bike")),
        ("cycling", Some("bike")),
        ("mountain_biking", Some("bike")),
        ("1", Some("bike")),
        ("Run", Some("run")),
        ("trail_running", Some("run")),
        ("9", Some("run")),
        ("swimming", None),
        ("", None),
    ];
    for (kind, want) in cases {
        let got = read(&format!(
            r#"<gpx><trk><type>{kind}</type><trkseg><trkpt lat="1" lon="2"/><trkpt lat="1.1" lon="2"/></trkseg></trk></gpx>"#
        ));
        assert_eq!(got.activity.as_deref(), want, "{kind}");
    }
}
