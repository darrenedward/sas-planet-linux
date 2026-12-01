use super::fix::Fix;
use nmea::sentences::FixType;

/// What a sentence told us.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Update {
    None,
    Fix,      // G3: altitude/fix-type/satellites/HDOP/time/etc changed, no position/motion
    Motion,   // speed/course changed
    Position, // lat/lon changed
}

/// Parses one NMEA 0183 sentence into `fix`.
pub fn parse_line(line: &str, fix: &mut Fix) -> Update {
    let line = line.trim();
    if !line.starts_with('$') {
        return Update::None;
    }
    let mut parser = nmea::Nmea::default();
    match parser.parse(line) {
        Ok(_) => {}
        // B5: a checksum-valid sentence `nmea` doesn't merge into `Nmea`
        // (e.g. HDT/GST/VHW/ZDA) is NOT dropped; it just has nothing to add.
        Err(nmea::Error::Unsupported(_)) => {}
        Err(_) => return Update::None, // bad checksum / non-ASCII / malformed
    }
    let mut update = Update::None;
    if let (Some(lat), Some(lon)) = (parser.latitude, parser.longitude) {
        // Keep reporting position-bearing fixes even while stationary. The GPS
        // trail filters duplicate coordinates, while Track recording needs the
        // fresh timestamp and motion fields from each position sentence.
        fix.lon = lon;
        fix.lat = lat;
        update = Update::Position;
        fix.valid = parser
            .fix_type
            .map(|t| t != FixType::Invalid)
            .unwrap_or(true);
    }
    if let Some(ft) = parser.fix_type {
        let label = format!("{ft:?}");
        if label != fix.fix_type {
            fix.fix_type = label;
        }
    }
    if let Some(a) = parser.altitude {
        fix.altitude_m = Some(a);
        update = update.max(Update::Fix);
    }
    if let Some(s) = parser.num_of_fix_satellites {
        fix.satellites = Some(s);
        update = update.max(Update::Fix);
    }
    if let Some(h) = parser.hdop {
        fix.hdop = Some(h);
        update = update.max(Update::Fix);
    }
    if let Some(v) = parser.speed_over_ground {
        fix.sog_kn = Some(v);
        update = update.max(Update::Motion);
    }
    if let Some(c) = parser.true_course {
        fix.cog_deg = Some(c);
        update = update.max(Update::Motion);
    }
    if let Some(t) = parser.fix_time {
        fix.time = Some(t.format("%H:%M:%S").to_string());
    }
    if let Some(d) = parser.fix_date {
        fix.date = Some(d.format("%d%m%y").to_string());
    }
    // G4: more NMEA fields from `nmea::Nmea` (GSA/GSV), previously ignored.
    if let Some(v) = parser.vdop {
        fix.vdop = Some(v);
        update = update.max(Update::Fix);
    }
    if let Some(p) = parser.pdop {
        fix.pdop = Some(p);
        update = update.max(Update::Fix);
    }
    if let Some(g) = parser.geoid_separation {
        fix.geoid_separation_m = Some(g);
    }
    update
}

#[cfg(test)]
mod tests {
    use super::*;

    const GGA: &str = "GPGGA,092751.000,4054.2626,S,17613.1968,E,1,9,0.9,14.3,M,22.5,M,,";
    const RMC: &str = "GPRMC,092751.000,A,4054.2626,S,17613.1968,E,5.40,47.02,291126,,,A";

    fn with_checksum(body: &str) -> String {
        let sum = body.bytes().fold(0u8, |a, b| a ^ b);
        format!("${body}*{sum:02X}")
    }

    #[test]
    fn bad_checksum_is_rejected() {
        let mut fix = Fix::default();
        assert_eq!(
            parse_line(
                "$GPGGA,092751.000,4054.2626,S,17613.1968,E,1,9,0.9,14.3,M,22.5,M,,*00",
                &mut fix
            ),
            Update::None
        );
    }

    #[test]
    fn gga_then_rmc_fill_the_fix() {
        let mut fix = Fix::default();
        assert!(parse_line(&with_checksum(GGA), &mut fix) >= Update::Position);
        assert_eq!(parse_line("garbage", &mut fix), Update::None);
        assert!(parse_line(&with_checksum(RMC), &mut fix) >= Update::Motion);
        assert!(fix.valid);
        assert!((fix.lat + 40.9043767).abs() < 1e-5, "{}", fix.lat);
        assert!((fix.lon - 176.2199467).abs() < 1e-5, "{}", fix.lon);
        assert_eq!(fix.satellites, Some(9));
        assert!((fix.sog_kn.unwrap() - 5.4).abs() < 1e-3);
        assert!((fix.cog_deg.unwrap() - 47.02).abs() < 1e-2);
        assert_eq!(fix.time.as_deref(), Some("09:27:51"));
    }

    #[test]
    fn unchanged_position_still_reports_a_fresh_position_fix() {
        let sentence = with_checksum(GGA);
        let mut fix = Fix::default();
        assert_eq!(parse_line(&sentence, &mut fix), Update::Position);
        assert_eq!(parse_line(&sentence, &mut fix), Update::Position);
    }
}
