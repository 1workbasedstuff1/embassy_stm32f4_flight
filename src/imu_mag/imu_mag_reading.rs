use crate::imu_mag::mpu6050::{mpu6050_init, ACCEL_XOUT_H, MPU6050_ADDR};
use crate::imu_mag::qmc5883l::{qmc5883_init, QMC5883_ADDR, QMC5883_XOUT_H};
use core::fmt::Write;
use embassy_stm32::i2c::{I2c, Master};
use embassy_stm32::mode::Async;
use embassy_time::{self, Instant};
use heapless::String;
use {defmt_rtt as _, panic_probe as _};

const QUEUE_DEPTH: usize = 4;
// needed for producer consumer pattern
use embassy_sync::blocking_mutex::raw::ThreadModeRawMutex;

// needed for "thread" tasking

// task that constantly sends data over global CHANNEL
// prepares gps sentences
#[embassy_executor::task]
pub async fn imu_and_mag_producer(
    mut i2c: I2c<'static, Async, Master>,
    sender: embassy_sync::channel::Sender<'static, ThreadModeRawMutex, String<128>, QUEUE_DEPTH>,
) {
    // initialise mpu6050 and qmc5883l
    mpu6050_init(&mut i2c).await;
    qmc5883_init(&mut i2c).await;

    let mut accel_x: i16;
    let mut accel_y: i16;
    let mut accel_z: i16;

    let mut gyro_x: i16;
    let mut gyro_y: i16;
    let mut gyro_z: i16;

    let mut raw_imu = [0u8; 14];

    let mut mag_x: i16;
    let mut mag_y: i16;
    let mut mag_z: i16;

    let mut raw_mag = [0u8; 6];

    // let mut t1 = I
    let mut last = Instant::now();

    loop {
        let now = Instant::now();
        let dt = now.duration_since(last).as_micros();
        last = now; // reset for next iteration

        // let time = (dt as f32) / 1_000_000.;

        i2c.write_read(QMC5883_ADDR, &[QMC5883_XOUT_H], &mut raw_mag)
            .await
            .unwrap();

        i2c.write_read(MPU6050_ADDR, &[ACCEL_XOUT_H], &mut raw_imu)
            .await
            .unwrap();

        // form into bytes

        accel_x = i16::from_be_bytes([raw_imu[0], raw_imu[1]]);
        accel_y = i16::from_be_bytes([raw_imu[2], raw_imu[3]]);
        accel_z = i16::from_be_bytes([raw_imu[4], raw_imu[5]]);

        gyro_x = i16::from_be_bytes([raw_imu[8], raw_imu[9]]);
        gyro_y = i16::from_be_bytes([raw_imu[10], raw_imu[11]]);
        gyro_z = i16::from_be_bytes([raw_imu[12], raw_imu[13]]);

        mag_x = i16::from_be_bytes([raw_mag[1], raw_mag[0]]);
        mag_y = i16::from_be_bytes([raw_mag[3], raw_mag[2]]);
        mag_z = i16::from_be_bytes([raw_mag[5], raw_mag[4]]);

        let mut full_message: String<128> = String::new();
        write!(
            full_message,
            "MX: {}, MY: {}, MZ: {}, AX: {}, AY: {}, AZ: {}, gX: {}, gY: {}, gZ: {}, t: {}\r\n",
            mag_x, mag_y, mag_z, accel_x, accel_y, accel_z, gyro_x, gyro_y, gyro_z, dt,
        )
        .ok();

        sender.send(full_message).await;
    }
}
