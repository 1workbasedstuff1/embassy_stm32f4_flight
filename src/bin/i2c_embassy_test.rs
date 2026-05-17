#![no_std]
#![no_main]

// the embassy executor run time
use embassy_executor::Spawner;
use embassy_stm32::bind_interrupts;
use embassy_stm32::i2c::I2c;
use embassy_stm32::usart::Config;
use embassy_stm32::usart::Uart;
use stm32f4_blink::mpu6050;
use stm32f4_blink::mpu6050::mpu6050_init;
use stm32f4_blink::mpu6050::mpu6050_init_dbg;
use {defmt_rtt as _, panic_probe as _};

// at lowest level we write a raw interrupt handler
// manually check each flag - very error prone

// bind_interrupts gets the prewritten interrupt handler
// expands to ISR table
// Irqs is token struct
//
// bind_interrupts implements the trait:
//      Binding<USART2, InterruptHandler<USART2>>
//
// which the Uart::new function must take in
//
// VERY CLEVER IMPLEMENTATION
bind_interrupts!(
    struct Irqs {
        USART2 => embassy_stm32::usart::InterruptHandler<embassy_stm32::peripherals::USART2>;
        // expert handler written by EMBASSY MAINTATINER
        // newer version requires DMA interrupt handling
        DMA1_STREAM5 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA1_CH5>;
        DMA1_STREAM6 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA1_CH6>;

        // I2C1_EV - EventInterruptHandler
        // I2C1_ER - ErrorInterruptHandler
        I2C1_EV => embassy_stm32::i2c::EventInterruptHandler<embassy_stm32::peripherals::I2C1>;
        I2C1_ER => embassy_stm32::i2c::ErrorInterruptHandler<embassy_stm32::peripherals::I2C1>;

        // Bind interrupts for I2C dma
        DMA1_STREAM7 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA1_CH7> ;
        DMA1_STREAM0 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA1_CH0> ;
    }
);

// have to add macro and add argument
#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    // spawn in peripherals similar to PAC
    let p = embassy_stm32::init(Default::default());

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

    loop {
        // usart.write(b"hello\r\n").await.unwrap();
    }
}
