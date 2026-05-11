#![no_std]
#![no_main]

use defmt::info;
use embassy_executor::Spawner;
use embassy_stm32::gpio::{Level, Output, Speed};
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());

    // PA5 is the onboard LED on Nucleo-F411RE; change to your board's LED pin
    let mut led = Output::new(p.PA5, Level::High, Speed::Low);

    info!("Blink starting!");

    loop {
        led.set_high();
        Timer::after_millis(100).await;

        led.set_low();
        Timer::after_millis(2000).await;
    }
}
