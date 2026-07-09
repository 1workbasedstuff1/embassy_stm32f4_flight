#![no_std]
use embassy_stm32::i2c::{I2c, Master};
use embassy_stm32::mode::Async;
use embassy_stm32::peripherals::I2C1;
use embassy_stm32::usart::Uart;

// MPU6050 I2C address when AD0 = GND
pub const MPU6050_ADDR: u8 = 0x68;

// Accelerometer output registers
pub const ACCEL_XOUT_H: u8 = 0x3B;
pub const ACCEL_XOUT_L: u8 = 0x3C;
pub const ACCEL_YOUT_H: u8 = 0x3D;
pub const ACCEL_YOUT_L: u8 = 0x3E;
pub const ACCEL_ZOUT_H: u8 = 0x3F;
pub const ACCEL_ZOUT_L: u8 = 0x40;

// Gyroscope output registers
pub const GYRO_XOUT_H: u8 = 0x43;
pub const GYRO_XOUT_L: u8 = 0x44;
pub const GYRO_YOUT_H: u8 = 0x45;
pub const GYRO_YOUT_L: u8 = 0x46;
pub const GYRO_ZOUT_H: u8 = 0x47;
pub const GYRO_ZOUT_L: u8 = 0x48;

// Configuration registers
pub const GYRO_CONFIG: u8 = 0x1B;
pub const ACCEL_CONFIG: u8 = 0x1C;
pub const PWR_MGMT_1: u8 = 0x6B;

// MPU6050 uses 100khz standard by default, can use 400khz
pub async fn mpu6050_init(i2c1: &mut I2c<'_, Async, Master>) {
    // Sorts issues upon reset
    let wake_data: u8 = 0x00; // PWR_MGMT_1 = 0 (wake)

    // i2c::i2c1_burst_write(i2c1, MPU6050_ADDR, 0x6B, 1, &[wake_data]);
    i2c1.write(MPU6050_ADDR, &[0x6B, wake_data]).await.unwrap();

    let cfg: u8 = (1 << 3) | (0 << 4); // AFS_SEL = 01
                                       // Setting +- 4g resolution
                                       // Setting +- 500 degrees per second

    // i2c::i2c1_burst_write(i2c1, MPU6050_ADDR, GYRO_CONFIG, 1, &[cfg]);

    // &write_buf: [WRITE_ADDR, byte1, byte2 ... ]
    i2c1.write(MPU6050_ADDR, &[ACCEL_CONFIG, cfg])
        .await
        .unwrap();

    i2c1.write(MPU6050_ADDR, &[GYRO_CONFIG, cfg]).await.unwrap();
}

pub async fn mpu6050_init_dbg(i2c1: &mut I2c<'_, Async, Master>, uart: &mut Uart<'_, Async>) {
    // write!(uart, "mpu: starting init\n").unwrap;
    uart.write(b"mpu: starting init\r\n").await.unwrap();

    let wake_data: u8 = 0x00;
    // write!(
    //     uart,
    //     "mpu: sending wake command to 0x{:02X}\n",
    //     MPU6050_ADDR
    // )
    // .ok();

    uart.write(b"sending wake command to 0x{:02X}\r\n")
        .await
        .unwrap();

    // write!(uart, "Sending address byte: {:x}\n", MPU6050_ADDR << 1);
    // WARN no formatting
    uart.write(b"Sending address byte: {:x}\r\n").await.unwrap();

    // i2c::i2c1_burst_write_dbg(i2c1, MPU6050_ADDR, 0x6B, 1, &[wake_data], uart);
    i2c1.write(MPU6050_ADDR, &[0x6B, wake_data]).await.unwrap();
    // write!(uart, "mpu: wake ok\n").ok(); // if this doesn't print, wake is the crash
    uart.write(b"mpu wake ok\r\n").await.unwrap();

    let cfg: u8 = (1 << 3) | (0 << 4);
    // write!(uart, "mpu: sending accel config 0x{:02X}\n", cfg).ok();
    uart.write(b"mpu: sending accel config 0x{:02X}\r\n")
        .await
        .unwrap();

    // i2c::i2c1_burst_write_dbg(i2c1, MPU6050_ADDR, ACCEL_CONFIG, 1, &[cfg], uart);
    i2c1.write(MPU6050_ADDR, &[ACCEL_CONFIG, cfg])
        .await
        .unwrap();
    // write!(uart, "mpu: accel config ok\n").ok(); // if this doesn't print, accel cfg is the crash
    uart.write(b"mpu accel config ok\r\n").await.unwrap();

    // write!(uart, "mpu: sending gyro config\n").ok();
    uart.write(b"mpu: senfing gyro config\r\n").await.unwrap();
    // i2c::i2c1_burst_write_dbg(i2c1, MPU6050_ADDR, GYRO_CONFIG, 1, &[cfg], uart);
    i2c1.write(MPU6050_ADDR, &[GYRO_CONFIG, cfg]).await.unwrap();
    // write!(uart, "mpu: gyro config ok\n").ok();

    // write!(uart, "mpu: init complete\n").ok();
    uart.write(b"mpu init complete\r\n").await.ok();
}
