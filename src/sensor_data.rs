// our architecture is to send multiple sensor data types in each of our sensor
// tasks, then once the data is recieved we then want to update the kalman filter
// based on those values

use crate::gps::GpsData;

// NOTE: later add IMU and magnetometer
pub enum SensorMessage {
    Gps(GpsData),
}

// pub struct Accel {
//     x: i16,
//     y: i16,
//     z: i16,
// }
//
// pub struct Gyro {
//     x: i16,
//     y: i16,
//     z: i16,
// }
//
// pub struct Magnetometer {
//     x: i16,
//     y: i16,
//     z: i16,
// }
