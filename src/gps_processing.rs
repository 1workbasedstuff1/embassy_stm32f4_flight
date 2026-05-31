use heapless;

pub fn handle_gpgsa(gps_message: &str) -> Option<&str> {
    if let Some(gpgsa) = gps_message.find("$GPGSA") {
        if let Some(end_line) = gps_message[gpgsa..].find("\n") {
            return Some(&gps_message[gpgsa..gpgsa + end_line]);
        }
    }
    None
}

pub fn handle_gpgsv(gps_message: &str) -> Option<&str> {
    if let Some(gpgsv) = gps_message.find("$GPGSV") {
        // println!();
        if let Some(end_line) = gps_message[gpgsv..].find("\n") {
            return Some(&gps_message[gpgsv..gpgsv + end_line]);
        }
    }
    None
}

pub fn handle_gpgll(gps_message: &str) -> Option<&str> {
    if let Some(gpgll) = gps_message.find("$GPGLL") {
        if let Some(end_line) = gps_message[gpgll..].find("\n") {
            return Some(&gps_message[gpgll..gpgll + end_line]);
        }
    }
    None
}

pub fn handle_gprmc(gps_message: &str) -> Option<&str> {
    if let Some(gprmc) = gps_message.find("$GPRMC") {
        if let Some(end_line) = gps_message[gprmc..].find("\n") {
            return Some(&gps_message[gprmc..gprmc + end_line]);
        }
    }
    None
}

pub fn handle_gpvtg(gps_message: &str) -> Option<&str> {
    if let Some(gpvtg) = gps_message.find("$GPVTG") {
        if let Some(end_line) = gps_message[gpvtg..].find("\n") {
            return Some(&gps_message[gpvtg..gpvtg + end_line]);
        }
    }
    None
}

pub fn handle_gpgga(gps_message: &str) -> Option<&str> {
    if let Some(gpgga) = gps_message.find("$GPGGA") {
        if let Some(end_line) = gps_message[gpgga..].find("\n") {
            return Some(&gps_message[gpgga..gpgga + end_line]);
        }
    }
    None
}

// -------------------------------
// HELPER Functions before parsing
// -------------------------------
pub fn apply_hemisphere(value: f32, hemisphere: u8) -> f32 {
    match hemisphere {
        b'S' | b'W' => -value,
        _ => value,
    }
}

pub fn parse_lat(lat_str: &str) -> Option<f32> {
    // safety to check whether the string arrives empty
    if lat_str.len() < 3 {
        return None;
    }
    // "5236.34290" -> degrees = "52", minutes = "36.34290"
    let degrees: f32 = lat_str[..2].parse().ok()?;
    let minutes: f32 = lat_str[2..].parse().ok()?;

    Some(degrees + (minutes / 60.0))
}

pub fn parse_lon(lon_str: &str) -> Option<f32> {
    // safety to check whether the string arrives empty
    if lon_str.len() < 4 {
        return None;
    }
    let degrees: f32 = lon_str[..3].parse().ok()?;
    let minutes: f32 = lon_str[3..].parse().ok()?;
    Some(degrees + (minutes / 60.0))
}

// -----------------------------
//           PARSING
// -----------------------------
#[derive(Debug, PartialEq)]
pub struct GpgsaData {
    // not really needed
    pub mode1: Option<u8>,
    pub mode2: Option<u8>,

    // SV1 ... SV12
    pub satellites: [Option<u8>; 12],

    // already in linear metre noise
    // Geodetic noise ECEF frame
    pub pdop: Option<f32>,
    pub hdop: Option<f32>,
    pub vdop: Option<f32>,
}
pub fn gpgsa_len(gpgsa_line: &str) -> usize {
    // GPGSA format
    // $GPGSA,mode1, mode2 ,SV1 , ... ,SV12, PDOP, HDOP, VDOP, Check sum
    let components = gpgsa_line.split(',').count();
    components
}

pub fn gpgsa_parse(gpgsa_line: &str) -> Option<GpgsaData> {
    let mut parts = gpgsa_line.split(',');
    parts.next();

    let mode1 = parts.next()?.as_bytes().first().copied();
    let mode2 = parts.next()?.parse::<u8>().ok();

    let mut satellites = [None; 12];
    for slot in satellites.iter_mut() {
        *slot = parts.next()?.parse::<u8>().ok();
    }

    let pdop = parts.next()?.parse::<f32>().ok();
    let hdop = parts.next()?.parse::<f32>().ok();
    let vdop = parts.next()?.split('*').next()?.parse::<f32>().ok();

    Some(GpgsaData {
        mode1: mode1,
        mode2: mode2,
        satellites: satellites,
        pdop: pdop,
        hdop: hdop,
        vdop: vdop,
    })
}

// *GPGGA,time, latitude, N/S, longitude, E/W, fix_quality, num_satellites, ...
//   HDOP, altitude, M, geoid_separation, M, dgps_age, dgps_station *checksum
#[derive(Debug, PartialEq)]
pub struct GpggaData {
    pub time: Option<f32>,
    pub latitude: Option<f32>, // conversion will be done withing function
    pub north_east: Option<u8>,
    pub longitude: Option<f32>,
    pub east_west: Option<u8>,
    pub fix_quality: Option<u8>,
    pub num_satellites: Option<u8>,
    pub hdop: Option<f32>,
    pub altitude: Option<f32>,
    pub marker_geoid: Option<u8>,
    pub geoid_separation: Option<f32>,
    pub dgps_age: Option<u8>,
    pub dgps_station: Option<u8>,
}

pub fn gpgga_parse(gpgga_line: &str) -> Option<GpggaData> {
    let mut parts = gpgga_line.split(',');

    parts.next(); // skip $GPGGA

    let time = parts.next()?.parse::<f32>().ok();

    let lat_raw = parse_lat(parts.next()?);
    let north_south = parts.next()?.as_bytes().first().copied();
    let latitude = match (lat_raw, north_south) {
        (Some(v), Some(h)) => Some(apply_hemisphere(v, h)),
        _ => None,
    };

    let lon_raw = parse_lon(parts.next()?);
    let east_west_byte = parts.next()?.as_bytes().first().copied();
    let longitude = match (lon_raw, east_west_byte) {
        (Some(v), Some(h)) => Some(apply_hemisphere(v, h)),
        _ => None,
    };

    let fix_quality = parts.next()?.parse::<u8>().ok();
    let num_satellites = parts.next()?.parse::<u8>().ok();
    let hdop = parts.next()?.parse::<f32>().ok();
    let altitude = parts.next()?.parse::<f32>().ok();
    let marker_geoid = parts.next()?.as_bytes().first().copied(); // "M"
    let geoid_separation = parts.next()?.parse::<f32>().ok();
    parts.next(); // skip second "M"
    let dgps_age = parts.next()?.parse::<u8>().ok();
    // checksum is attached: "0000*47" — strip it
    let dgps_station = parts.next()?.split('*').next()?.parse::<u8>().ok();

    Some(GpggaData {
        time,
        latitude,
        north_east: north_south,
        longitude,
        east_west: east_west_byte,
        fix_quality,
        num_satellites,
        hdop,
        altitude,
        marker_geoid,
        geoid_separation,
        dgps_age,
        dgps_station,
    })
}

// $GPRMC, UTC timing, status, latitude, N/S, longitude, E/W, speed, course, date, mag_variation, ...
//   var_E/W, mode *checksum
#[derive(Debug, PartialEq)]
pub struct GprmcData {
    pub utc_time: Option<f32>,      // hhmmss.ss
    pub status: Option<u8>,         // A = active/valid, V = void/invalid
    pub latitude: Option<f32>,      // degrees, use f64 for GPS precision
    pub lat_direction: Option<u8>,  // N or S
    pub longitude: Option<f32>,     // degrees
    pub lon_direction: Option<u8>,  // E or W
    pub speed_knots: Option<f32>,   // speed over ground in knots
    pub course: Option<f32>,        // course over ground, true north, degrees
    pub date: Option<u32>,          // ddmmyy
    pub mag_variation: Option<f32>, // magnetic variation, degrees
    pub var_direction: Option<u8>,  // E or W
    pub mode: Option<u8>,           // A = autonomous, D = differential, E = estimated, N = invalid
}

pub fn parse_gprmc(gprmc_line: &str) -> Option<GprmcData> {
    let mut parts = gprmc_line.split(',');

    parts.next()?; // skip $GPRMC

    let utc_time = parts.next().and_then(|s| s.parse::<f32>().ok());

    let status = parts.next().and_then(|s| s.bytes().next()); // b'A' or b'V'

    let latitude_raw = parts.next().and_then(|s| parse_lat(s));

    let lat_direction = parts.next().and_then(|s| s.bytes().next()); // b'N' or b'S'

    let latitude = match (latitude_raw, lat_direction) {
        (Some(lat), Some(d)) => Some(apply_hemisphere(lat, d)),
        _ => None,
    };

    let longitude_raw = parts.next().and_then(|s| parse_lon(s));

    let lon_direction = parts.next().and_then(|s| s.bytes().next()); // b'E' or b'W'

    let longitude = match (longitude_raw, lon_direction) {
        (Some(lon), Some(dir)) => Some(apply_hemisphere(lon, dir)),
        _ => None,
    };

    let speed_knots = parts.next().and_then(|s| s.parse::<f32>().ok());

    let course = parts.next().and_then(|s| s.parse::<f32>().ok());

    let date = parts.next().and_then(|s| s.parse::<u32>().ok());

    let mag_variation = parts.next().and_then(|s| s.parse::<f32>().ok());

    let var_direction = parts.next().and_then(|s| s.bytes().next()); // b'E' or b'W'

    let mode = parts
        .next()
        .and_then(|s| s.split('*').next()) // strip checksum
        .and_then(|s| s.bytes().next()); // b'A', b'D', b'E', b'N'

    Some(GprmcData {
        utc_time,
        status,
        latitude,
        lat_direction,
        longitude,
        lon_direction,
        speed_knots,
        course,
        date,
        mag_variation,
        var_direction,
        mode,
    })
}

// function is designed to work with
// match uart.read(&mut byte).await
// we fix sentence length to 90 as gps has max length 83
//
// we want this function to return when it has a complete sentence formed
pub fn nmea_sentence(
    nmea_sentence: &mut [u8; 90],
    sentence_len: &mut usize,
    read_result: Result<u8, embassy_stm32::usart::Error>,
) -> Option<[u8; 90]> {
    match read_result {
        Ok(b) => match b {
            b'\n' => {
                if *sentence_len > 0 && nmea_sentence[*sentence_len - 1] == b'\r' {
                    *sentence_len -= 1;
                }
                if *sentence_len > 0 && nmea_sentence[0] == b'$' {
                    let mut msg = [0u8; 90];
                    msg[..*sentence_len].copy_from_slice(&nmea_sentence[..*sentence_len]);
                    *sentence_len = 0; // reset after capture
                    return Some(msg);
                }
                *sentence_len = 0;
                None
            }
            b'\r' => None,
            b => {
                if *sentence_len < 90 {
                    nmea_sentence[*sentence_len] = b;
                    *sentence_len += 1;
                } else {
                    *sentence_len = 0;
                }
                None
            }
        },
        Err(_) => {
            *sentence_len = 0;
            None
        }
    }
}

// NOTE: design pattern
#[derive(Default)]
pub struct PartialGPSData {
    pub latitude: Option<f32>,
    pub longitude: Option<f32>,
    pub altitude: Option<f32>,
    pub hdop: Option<f32>,
    pub pdop: Option<f32>,
    pub vdop: Option<f32>,
}

impl PartialGPSData {
    pub fn try_complete(&mut self) -> Option<GpsData> {
        let result = GpsData {
            latitude: self.latitude?,
            longitude: self.longitude?,
            altitude: self.altitude?,
            pdop: self.pdop?,
            hdop: self.hdop?,
            vdop: self.vdop?,
        };
        // if we succedd reset all field
        *self = Self::default();
        Some(result)
    }
}

pub struct GpsData {
    pub latitude: f32,
    pub longitude: f32,
    pub altitude: f32,
    pub hdop: f32,
    pub pdop: f32,
    pub vdop: f32,
}
