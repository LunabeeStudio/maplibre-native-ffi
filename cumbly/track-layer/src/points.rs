//! The `track-points` string: its decoding and its projection.

use core::fmt;
use core::ops::Range;

use base64::Engine as _;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

/// The bytes of one packed point: `f64` longitude and latitude in degrees,
/// `f32` altitude in meters above sea level, and red, green, blue and alpha.
pub(crate) const RECORD_SIZE: usize = 24;

/// Standard base64, with or without padding. The engine takes padding as it
/// comes, so a short run of `=` that the alphabet's rules would refuse, such as
/// `TQ=`, decodes; the packed points never need padding.
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

const MAX_LATITUDE: f64 = 85.051_128_779_806_59;

/// A point of the track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Point {
    /// Web Mercator world units, east and south, with the longitude as the
    /// track has it: not wrapped into the first world copy.
    pub(crate) world: [f64; 2],
    /// Meters above sea level.
    pub(crate) altitude: f32,
    pub(crate) color: [u8; 4],
    /// The Web Mercator length of the line up to the point, over the whole
    /// line's: 0 at the first point and 1 at the last, or 0 throughout a line
    /// without length.
    pub(crate) fraction: f32,
}

impl Point {
    /// The point in Web Mercator world units, its longitude wrapped into the
    /// first world copy: `[0, 1)` east, `[0, 1]` south.
    pub(crate) fn wrapped(&self) -> [f64; 2] {
        [self.world[0].rem_euclid(1.0), self.world[1]]
    }

    /// Where the point is from `origin`, in world units, as the vertices of a
    /// mesh hold it.
    pub(crate) fn offset_from(&self, origin: [f64; 2]) -> [f32; 2] {
        [
            (self.world[0] - origin[0]) as f32,
            (self.world[1] - origin[1]) as f32,
        ]
    }

    fn is_at(&self, world: [f64; 2]) -> bool {
        self.world == world
    }
}

/// The decoded `track-points`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Track {
    /// The points in order, none at the position of the one before it.
    pub(crate) points: Vec<Point>,
}

/// Why `track-points` is not a track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TrackError {
    Base64,
    Length(usize),
    NotFinite(usize),
}

impl fmt::Display for TrackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Base64 => f.write_str("track-points is not valid base64"),
            Self::Length(bytes) => {
                write!(
                    f,
                    "track-points holds {bytes} bytes, not a multiple of {RECORD_SIZE}"
                )
            }
            Self::NotFinite(index) => write!(
                f,
                "track-points point {index} has a coordinate that is not finite"
            ),
        }
    }
}

impl Track {
    /// Decodes `text`, the base64 of the packed points; an empty string is a
    /// track without points.
    pub(crate) fn parse(text: &str) -> Result<Self, TrackError> {
        let bytes = BASE64.decode(text).map_err(|_| TrackError::Base64)?;
        if !bytes.len().is_multiple_of(RECORD_SIZE) {
            return Err(TrackError::Length(bytes.len()));
        }
        let (chunks, _) = bytes.as_chunks::<RECORD_SIZE>();
        let mut records = Vec::with_capacity(chunks.len());
        for (index, record) in chunks.iter().enumerate() {
            let longitude = f64::from_le_bytes(field(record, 0));
            let latitude = f64::from_le_bytes(field(record, 8));
            let altitude = f32::from_le_bytes(field(record, 16));
            if !(longitude.is_finite() && latitude.is_finite() && altitude.is_finite()) {
                return Err(TrackError::NotFinite(index));
            }
            records.push((longitude, latitude, altitude, field(record, 20)));
        }
        // A point at the position of the one before it leaves the line without a
        // direction there, so the joins on either side of it would butt.
        let mut points: Vec<Point> = Vec::with_capacity(records.len());
        let mut lengths = Vec::with_capacity(records.len());
        let mut length = 0.0;
        for (longitude, latitude, altitude, color) in records {
            let world = mercator(longitude, latitude);
            if let Some(previous) = points.last() {
                if previous.is_at(world) {
                    continue;
                }
                length += (world[0] - previous.world[0]).hypot(world[1] - previous.world[1]);
            }
            lengths.push(length);
            points.push(Point {
                world,
                altitude,
                color,
                fraction: 0.0,
            });
        }
        if length > 0.0 {
            for (point, along) in points.iter_mut().zip(lengths) {
                point.fraction = (along / length) as f32;
            }
        }
        Ok(Self { points })
    }
}

/// The ranges of points that the meshes of a line hold: a mesh holds at most
/// `limit` points, at least two, and ends before the first point that is more
/// than `reach` world units from its first, east or south, unless that leaves a
/// single point. A mesh starts at the point its predecessor ends at, so that
/// every segment is in one mesh and the line has no gap. A line of fewer than
/// two points has none.
pub(crate) fn cuts(points: &[Point], limit: usize, reach: f64) -> Vec<Range<usize>> {
    let mut cuts = Vec::new();
    let mut start = 0;
    while start + 1 < points.len() {
        let origin = points[start].world;
        let mut end = start + 2;
        while end < points.len()
            && end - start < limit
            && (points[end].world[0] - origin[0]).abs() <= reach
            && (points[end].world[1] - origin[1]).abs() <= reach
        {
            end += 1;
        }
        cuts.push(start..end);
        start = end - 1;
    }
    cuts
}

fn field<const N: usize>(record: &[u8; RECORD_SIZE], at: usize) -> [u8; N] {
    let mut bytes = [0; N];
    bytes.copy_from_slice(&record[at..at + N]);
    bytes
}

/// The position of a coordinate in the first world copy: Web Mercator world
/// units, `x` wrapped into `[0, 1)`.
pub(crate) fn world_position(longitude: f64, latitude: f64) -> [f64; 2] {
    let [_, y] = mercator(longitude, latitude);
    [(longitude + 180.0).rem_euclid(360.0) / 360.0, y]
}

/// The Web Mercator world position of a coordinate: `x` grows east from the
/// antimeridian at -180 degrees, `y` south from the north edge of the
/// projection, and both span one world copy over `[0, 1]`.
fn mercator(longitude: f64, latitude: f64) -> [f64; 2] {
    let latitude = latitude.clamp(-MAX_LATITUDE, MAX_LATITUDE).to_radians();
    let y =
        0.5 - (core::f64::consts::FRAC_PI_4 + latitude / 2.0).tan().ln() / core::f64::consts::TAU;
    [(longitude + 180.0) / 360.0, y]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(points: &[(f64, f64, f32, [u8; 4])]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for &(longitude, latitude, altitude, color) in points {
            bytes.extend_from_slice(&longitude.to_le_bytes());
            bytes.extend_from_slice(&latitude.to_le_bytes());
            bytes.extend_from_slice(&altitude.to_le_bytes());
            bytes.extend_from_slice(&color);
        }
        bytes
    }

    fn encode(bytes: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    #[test]
    fn what_is_not_base64_is_an_error() {
        for text in [
            "TWF*", "TWF u", "T", "TWFuT", "TW=E", "TWE==", "TWFu=", "-_-_",
        ] {
            assert_eq!(Err(TrackError::Base64), Track::parse(text), "{text}");
        }
    }

    #[test]
    fn an_empty_string_is_a_track_without_points() {
        assert_eq!(Track::parse(""), Ok(Track::default()));
    }

    #[test]
    fn points_decode_in_order_with_their_altitudes_and_colors() {
        let bytes = pack(&[
            (6.0, 45.0, 1500.0, [1, 2, 3, 4]),
            (6.5, 45.25, 2500.5, [255, 0, 128, 255]),
        ]);
        let track = Track::parse(&encode(&bytes)).unwrap();
        assert_eq!(2, track.points.len());
        assert_eq!(mercator(6.0, 45.0), track.points[0].world);
        assert_eq!(
            (1500.0, [1, 2, 3, 4]),
            (track.points[0].altitude, track.points[0].color)
        );
        assert_eq!(
            (2500.5, [255, 0, 128, 255]),
            (track.points[1].altitude, track.points[1].color)
        );
    }

    #[test]
    fn a_fraction_is_the_length_up_to_the_point_over_the_whole_length() {
        let bytes = pack(&[
            (0.0, 0.0, 0.0, [0; 4]),
            (10.0, 0.0, 0.0, [0; 4]),
            (40.0, 0.0, 0.0, [0; 4]),
        ]);
        let track = Track::parse(&encode(&bytes)).unwrap();
        let fractions: Vec<f32> = track.points.iter().map(|point| point.fraction).collect();
        assert_eq!(vec![0.0, 0.25, 1.0], fractions);
    }

    #[test]
    fn a_fraction_follows_the_mercator_length_of_a_bend() {
        let bytes = pack(&[
            (0.0, 0.0, 0.0, [0; 4]),
            (90.0, 0.0, 9000.0, [0; 4]),
            (90.0, 45.0, 0.0, [0; 4]),
        ]);
        let track = Track::parse(&encode(&bytes)).unwrap();
        let north = 0.5 - (core::f64::consts::FRAC_PI_4 * 1.5).tan().ln() / core::f64::consts::TAU;
        let (east, south) = (0.25, 0.5 - north);
        let expected = east / (east + south);
        assert!((f64::from(track.points[1].fraction) - expected).abs() < 1e-7);
        assert_eq!(1.0, track.points[2].fraction);
    }

    #[test]
    fn a_point_at_the_position_of_the_one_before_it_is_dropped() {
        let bytes = pack(&[
            (0.0, 0.0, 10.0, [1; 4]),
            (0.0, 0.0, 50.0, [2; 4]),
            (10.0, 0.0, 0.0, [3; 4]),
            (10.0, 0.0, 0.0, [3; 4]),
            (10.0, 0.0, 0.0, [3; 4]),
            (40.0, 0.0, 0.0, [4; 4]),
        ]);
        let track = Track::parse(&encode(&bytes)).unwrap();
        let colors: Vec<u8> = track.points.iter().map(|point| point.color[0]).collect();
        let fractions: Vec<f32> = track.points.iter().map(|point| point.fraction).collect();
        assert_eq!(vec![1, 3, 4], colors);
        assert_eq!(vec![0.0, 0.25, 1.0], fractions);
    }

    #[test]
    fn a_position_that_comes_back_is_kept() {
        let bytes = pack(&[
            (0.0, 0.0, 0.0, [0; 4]),
            (10.0, 0.0, 0.0, [0; 4]),
            (0.0, 0.0, 0.0, [0; 4]),
        ]);
        assert_eq!(3, Track::parse(&encode(&bytes)).unwrap().points.len());
    }

    #[test]
    fn a_track_of_one_position_is_one_point_without_length() {
        let bytes = pack(&[(5.0, 5.0, 0.0, [0; 4]), (5.0, 5.0, 100.0, [0; 4])]);
        let track = Track::parse(&encode(&bytes)).unwrap();
        assert_eq!(1, track.points.len());
        assert_eq!(0.0, track.points[0].fraction);
    }

    #[test]
    fn fractions_stay_precise_in_a_long_dense_line() {
        let step = 1e-6;
        let records: Vec<_> = (0..1000)
            .map(|i| (f64::from(i) * step, 0.0, 0.0, [0; 4]))
            .collect();
        let track = Track::parse(&encode(&pack(&records))).unwrap();
        assert_eq!(0.0, track.points[0].fraction);
        assert_eq!(1.0, track.points[999].fraction);
        assert!((f64::from(track.points[500].fraction) - 500.0 / 999.0).abs() < 1e-7);
    }

    fn along(xs: &[f64]) -> Vec<Point> {
        xs.iter()
            .map(|&x| Point {
                world: [x, 0.0],
                altitude: 0.0,
                color: [0; 4],
                fraction: 0.0,
            })
            .collect()
    }

    fn within_reach(count: usize) -> Vec<Point> {
        along(&(0..count).map(|i| i as f64 * 1e-9).collect::<Vec<_>>())
    }

    #[test]
    fn a_line_is_cut_into_meshes_that_share_their_joining_points() {
        let cuts = |count| cuts(&within_reach(count), 5, 1.0);
        assert_eq!(Vec::<Range<usize>>::new(), cuts(0));
        assert_eq!(Vec::<Range<usize>>::new(), cuts(1));
        assert_eq!(vec![0..2], cuts(2));
        assert_eq!(vec![0..5], cuts(5));
        assert_eq!(vec![0..5, 4..6], cuts(6));
        assert_eq!(vec![0..5, 4..9], cuts(9));
        assert_eq!(vec![0..5, 4..9, 8..10], cuts(10));
    }

    #[test]
    fn the_meshes_hold_every_segment_once() {
        for count in 2..40 {
            let cuts = cuts(&within_reach(count), 5, 1.0);
            let segments: usize = cuts.iter().map(|cut| cut.len() - 1).sum();
            assert_eq!(count - 1, segments, "{count}");
            assert!(
                cuts.iter().all(|cut| (2..=5).contains(&cut.len())),
                "{count}"
            );
            assert!(
                cuts.windows(2).all(|pair| pair[0].end - 1 == pair[1].start),
                "{count}"
            );
            assert_eq!(Some(count), cuts.last().map(|cut| cut.end), "{count}");
        }
    }

    #[test]
    fn a_mesh_ends_before_the_first_point_past_the_reach_of_its_first() {
        let points = along(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(vec![0..3, 2..5, 4..7], cuts(&points, 100, 2.0));
        assert_eq!(
            vec![0..2, 1..3, 2..4, 3..5, 4..6, 5..7],
            cuts(&points, 100, 1.0)
        );
    }

    #[test]
    fn a_segment_longer_than_the_reach_is_a_mesh_of_its_own() {
        let points = along(&[0.0, 10.0, 20.0]);
        assert_eq!(vec![0..2, 1..3], cuts(&points, 100, 1.0));
    }

    #[test]
    fn the_offsets_of_a_mesh_stay_precise_in_a_long_line() {
        let step = 1e-4;
        let points = along(
            &(0..50_000)
                .map(|i| 0.4 + f64::from(i) * step)
                .collect::<Vec<_>>(),
        );
        let reach = 2e-4;
        for cut in cuts(&points, 16_384, reach) {
            let origin = points[cut.start].world;
            for index in cut {
                let offset = points[index].offset_from(origin);
                let exact = points[index].world[0] - origin[0];
                assert!(f64::from(offset[0]).abs() <= reach + step);
                assert!((f64::from(offset[0]) - exact).abs() < 1e-11);
            }
        }
    }

    #[test]
    fn the_projection_is_web_mercator_from_the_first_point() {
        let bytes = pack(&[
            (0.0, 0.0, 0.0, [0; 4]),
            (90.0, 0.0, 0.0, [0; 4]),
            (0.0, 45.0, 0.0, [0; 4]),
        ]);
        let track = Track::parse(&encode(&bytes)).unwrap();
        let first = track.points[0].world;
        assert_eq!([0.5, 0.5], track.points[0].wrapped());
        assert_eq!([0.25, 0.0], track.points[1].offset_from(first));
        let north = 0.5 - (core::f64::consts::FRAC_PI_4 * 1.5).tan().ln() / core::f64::consts::TAU;
        let third = track.points[2].offset_from(first);
        assert!((f64::from(third[1]) - (north - 0.5)).abs() < 1e-7);
        assert_eq!(0.0, third[0]);
    }

    #[test]
    fn offsets_stay_precise_far_from_the_origin_of_the_world() {
        let near = 1e-6;
        let bytes = pack(&[
            (179.0, 60.0, 0.0, [0; 4]),
            (179.0 + near * 360.0, 60.0, 0.0, [0; 4]),
        ]);
        let track = Track::parse(&encode(&bytes)).unwrap();
        let offset = track.points[1].offset_from(track.points[0].world);
        assert!((f64::from(offset[0]) - near).abs() < 1e-12);
    }

    #[test]
    fn a_wrapped_point_is_in_the_first_world_copy_but_the_offsets_are_not() {
        let bytes = pack(&[(179.0, 0.0, 0.0, [0; 4]), (181.0, 0.0, 0.0, [0; 4])]);
        let track = Track::parse(&encode(&bytes)).unwrap();
        assert!((track.points[0].wrapped()[0] - 359.0 / 360.0).abs() < 1e-12);
        assert!((track.points[1].wrapped()[0] - 1.0 / 360.0).abs() < 1e-12);
        let offset = track.points[1].offset_from(track.points[0].world);
        assert!((f64::from(offset[0]) - 2.0 / 360.0).abs() < 1e-9);

        let bytes = pack(&[(-181.0, 0.0, 0.0, [0; 4])]);
        let track = Track::parse(&encode(&bytes)).unwrap();
        assert!((track.points[0].wrapped()[0] - 359.0 / 360.0).abs() < 1e-12);
    }

    #[test]
    fn a_latitude_past_the_projection_clamps_to_its_edge() {
        let bytes = pack(&[(0.0, 90.0, 0.0, [0; 4])]);
        let track = Track::parse(&encode(&bytes)).unwrap();
        assert!(track.points[0].wrapped()[1].abs() < 1e-9);
    }

    #[test]
    fn a_string_that_is_not_base64_is_an_error() {
        assert_eq!(Err(TrackError::Base64), Track::parse("not base64!"));
    }

    #[test]
    fn a_length_that_is_not_a_multiple_of_the_record_is_an_error() {
        let mut bytes = pack(&[(1.0, 2.0, 3.0, [0; 4])]);
        bytes.pop();
        assert_eq!(Err(TrackError::Length(23)), Track::parse(&encode(&bytes)));
        assert_eq!(Err(TrackError::Length(1)), Track::parse("AA=="));
    }

    #[test]
    fn a_coordinate_that_is_not_finite_is_an_error() {
        let bytes = pack(&[(1.0, 2.0, 3.0, [0; 4]), (1.0, 2.0, f32::NAN, [0; 4])]);
        assert_eq!(Err(TrackError::NotFinite(1)), Track::parse(&encode(&bytes)));
    }

    #[test]
    fn an_error_says_what_is_wrong() {
        assert_eq!(
            "track-points is not valid base64",
            TrackError::Base64.to_string()
        );
        assert_eq!(
            "track-points holds 25 bytes, not a multiple of 24",
            TrackError::Length(25).to_string()
        );
    }
}
