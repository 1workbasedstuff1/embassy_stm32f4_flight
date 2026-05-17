#![no_std]
#![no_main]

// the embassy executor run time
use core::fmt::Write;
use embassy_executor::Spawner;
use embassy_stm32::bind_interrupts;
use embassy_stm32::i2c::I2c;
use embassy_stm32::usart::Config;
use embassy_stm32::usart::Uart;
use heapless::String;
use stm32f4_blink::mpu6050;
use stm32f4_blink::mpu6050::mpu6050_init;
use stm32f4_blink::mpu6050::mpu6050_init_dbg;
use {defmt_rtt as _, panic_probe as _};

bind_interrupts!(
    struct Irqs {
        USART2 => embassy_stm32::usart::InterruptHandler<embassy_stm32::peripherals::USART2>;
        DMA1_STREAM5 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA1_CH5>;
        DMA1_STREAM6 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA1_CH6>;

        I2C1_EV => embassy_stm32::i2c::EventInterruptHandler<embassy_stm32::peripherals::I2C1>;
        I2C1_ER => embassy_stm32::i2c::ErrorInterruptHandler<embassy_stm32::peripherals::I2C1>;
        DMA1_STREAM7 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA1_CH7> ;
        DMA1_STREAM0 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA1_CH0> ;
    }
);

// have to add macro and add argument
#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());

    let mut accel_x: i16;
    let mut accel_y: i16;
    let mut accel_z: i16;

    let mut gyro_x: i16;
    let mut gyro_y: i16;
    let mut gyro_z: i16;

    let mut buf: String<64> = String::new();

    // UART2 TX = PA2, RX = PA3
    let mut usart = Uart::new(
        p.USART2,
        p.PA3,      // rx
        p.PA2,      // tx
        p.DMA1_CH6, // tx_DMA
        p.DMA1_CH5, // rx_DMA
        Irqs,       // proves interrupt is bound
        Config::default(),
    )
    .unwrap();

    let mut i2c = I2c::new(
        p.I2C1,
        p.PB8,      // SCL line
        p.PB9,      // SDA line
        p.DMA1_CH7, // we choose DMA stream 1 ch0 to
        // avoid conflict with UART
        p.DMA1_CH0, // RX stream 0 ch1 (possible error in embassy code)
        Irqs,
        embassy_stm32::i2c::Config::default(),
    );

    mpu6050_init_dbg(&mut i2c, &mut usart).await;
    let mut raw_imu_data = [0u8; 14];
    usart.write(b"beginning loop\r\n").await.unwrap();

    loop {
        // usart.write(b"beginning loop\r\n").await.unwrap();

        i2c.write_read(
            mpu6050::MPU6050_ADDR,
            &[mpu6050::ACCEL_XOUT_H],
            &mut raw_imu_data,
        )
        .await
        .unwrap();

        accel_x = i16::from_be_bytes([raw_imu_data[0], raw_imu_data[1]]);
        accel_y = i16::from_be_bytes([raw_imu_data[2], raw_imu_data[3]]);
        accel_z = i16::from_be_bytes([raw_imu_data[4], raw_imu_data[5]]);

        gyro_x = i16::from_be_bytes([raw_imu_data[8], raw_imu_data[9]]);
        gyro_y = i16::from_be_bytes([raw_imu_data[10], raw_imu_data[11]]);
        gyro_z = i16::from_be_bytes([raw_imu_data[12], raw_imu_data[13]]);

        write!(
            buf,
            "Ax: {}, Ay: {}, Az: {}, gx: {} , gy: {} , gz: {}\r\n",
            accel_x, accel_y, accel_z, gyro_x, gyro_y, gyro_z
        )
        .unwrap();
        usart.write(buf.as_bytes()).await.unwrap();
        buf.clear();
    }
}
