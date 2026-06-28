use core::{
    f32::{self, consts::PI},
    marker::PhantomData,
};
// use libm;

use micromath::F32Ext;
// use libm

// performs LLA gps coordinates to ECEF
static EARTH_EQUITORIAL_RADIUS: f32 = 6378137.;
static EARTH_POLAR_RADIUS: f32 = 6356752.3142;
static ECCENTRICITY_SQUARED: f32 = 0.00669437999014;

pub trait MathOps {
    // implemented for radians
    fn sin(x: f32) -> f32;
    fn cos(x: f32) -> f32;
    fn sqrt(x: f32) -> f32;
    // fn atan2(x: f32) -> f32;
}

impl MathOps for f32 {
    fn sqrt(x: f32) -> f32 {
        let result: f32;
        unsafe {
            core::arch::asm!(
                "VSQRT.F32 {0}, {1}",
                out(sreg) result,
                in(sreg) x,
            );
        }
        result
    }

    // NOTE: uses micromath
    fn sin(x: f32) -> f32 {
        x.sin()
    }

    fn cos(x: f32) -> f32 {
        x.cos()
    }

    // fn
}

pub struct Degrees;
pub struct Radians;
// type safety for unit
pub struct Wgs84<UnitDeg, UnitDist> {
    pub lattitude: f32,
    pub longitude: f32,
    pub altitude: f32,
    _unit_deg: PhantomData<UnitDeg>,
    _unit_dist: PhantomData<UnitDist>,
}

// NOTE: temporary fix to call unwrap
#[derive(Debug)]
pub enum Wgs84ConstructionError {
    WrongAltitude,
    WrongLatitude,
}

// units in degrees
impl Wgs84<Degrees, Metres> {
    pub fn new(
        lattitude: f32,
        longitude: f32,
        altitude: f32,
    ) -> Result<Wgs84<Degrees, Metres>, Wgs84ConstructionError> {
        if lattitude > 90. || lattitude < -90. {
            return Err(Wgs84ConstructionError::WrongAltitude);
        } else {
            Ok(Wgs84 {
                lattitude,
                longitude,
                altitude,
                _unit_deg: PhantomData,
                _unit_dist: PhantomData,
            })
        }
    }

    // all units inside are in metres and radians
    pub fn to_ecef<M: MathOps>(&self) -> Coordinates<Ecef, Metres> {
        const E_SQRD: f32 = 0.00669437999014;
        const A_EQUITORIAL: f32 = 6378137.;

        let lattitude_radian = self.lattitude * PI / 180.;
        let longitude_radian = self.longitude * PI / 180.;
        let h = self.altitude;

        // perform all needed trig calculations once
        let sin_lattitude = M::sin(lattitude_radian);
        let cos_lattitude = M::cos(lattitude_radian);

        let sin_longitude = M::sin(longitude_radian);
        let cos_longitude = M::cos(longitude_radian);

        let n = A_EQUITORIAL / (M::sqrt(1. - E_SQRD * sin_lattitude * sin_lattitude));

        let x = (n + h) * cos_lattitude * cos_longitude;
        let y = (n + h) * cos_lattitude * sin_longitude;
        let z = (n * (1. - E_SQRD) + h) * sin_lattitude;

        Coordinates {
            x,
            y,
            z,
            _system: PhantomData,
            _unit: PhantomData,
        }
    }
}

impl Coordinates<Ecef, Metres> {
    // here launchsite is my current gps location
    pub fn to_ned<M: MathOps>(&self) -> Coordinates<Ned<LaunchSite>, Metres> {
        let initial_frame = Wgs84::new(52.605768, -1.1209157, 79.4).unwrap();
        let ecef_origin = initial_frame.to_ecef::<M>();

        // NOTE required f64 for higher precision
        // since values of conversions are 7 digits already, we lose
        // alot of accuracy
        let delta_x = (self.x as f64) - ecef_origin.x as f64;
        let delta_y = self.y as f64 - ecef_origin.y as f64;
        let delta_z = self.z as f64 - ecef_origin.z as f64;

        // convert back to f32
        let delta_x = delta_x as f32;
        let delta_y = delta_y as f32;
        let delta_z = delta_z as f32;

        // build rotation matrix inputs from origin lat/lon
        let lat_rad = initial_frame.lattitude * PI / 180.;
        let lon_rad = initial_frame.longitude * PI / 180.;

        let sin_lat = M::sin(lat_rad);
        let cos_lat = M::cos(lat_rad);
        let sin_lon = M::sin(lon_rad);
        let cos_lon = M::cos(lon_rad);

        // apply rotation matrix R * delta
        // row 0 = North, row 1 = East, row 2 = Down
        let north = -sin_lat * cos_lon * delta_x + -sin_lat * sin_lon * delta_y + cos_lat * delta_z;

        let east = -sin_lon * delta_x + cos_lon * delta_y;

        let down = -cos_lat * cos_lon * delta_x + -cos_lat * sin_lon * delta_y + -sin_lat * delta_z;

        Coordinates {
            x: north,
            y: east,
            z: down,
            _system: PhantomData,
            _unit: PhantomData,
        }
    }
}

// markers for coordinates
pub struct Ecef;

// NED frame depends on the starting coordinates
pub struct Ned<Origin>(PhantomData<Origin>);
pub struct LaunchSite;

pub struct Metres;
pub struct Coordinates<System, Unit> {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    _system: PhantomData<System>,
    _unit: PhantomData<Unit>,
}
