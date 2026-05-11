#![no_std]
#![no_main]

use cortex_m::interrupt;
use defmt::info;
use embassy_executor::Spawner;
use embassy_stm32::exti::ExtiInput;
use embassy_stm32::gpio::{Input, Level, Output, Pull, Speed};
use embassy_stm32::usart::{Config, UartTx};
use embassy_stm32::{bind_interrupts, peripherals, usart};
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

bind_interrupts!(struct Irqs {
    USART2 => usart::InterruptHandler<peripherals::USART2>;
    DMA1_STREAM6 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA1_CH6>;
    DMA1_STREAM5 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA1_CH5>;
    EXTI15_10  => embassy_stm32::exti::InterruptHandler<embassy_stm32::interrupt::typelevel::EXTI15_10>;
});

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());

    // --- UART setup (USART2 on PA2/PA3 — the virtual COM port on Nucleo-F411RE) ---
    // default baud rate is 115200
    let mut uart_tx = UartTx::new(
        p.USART2,
        p.PA2,      // TX pin
        p.DMA1_CH6, // DMA channel for async TX
        Irqs,
        Config::default(),
    )
    .unwrap();

    // --- Button setup (PC13 = onboard USER button on Nucleo-F411RE) ---
    // ExtiInput combines the GPIO input + EXTI interrupt into one handle
    // let button_input = Input::new(p.PC13, Pull::Up);
    let mut button = ExtiInput::new(p.PC13, p.EXTI13, Pull::Up, Irqs);

    // --- LED setup ---
    let mut led = Output::new(p.PA5, Level::Low, Speed::Low);

    info!("Ready — press the button!");
    uart_tx.write(b"UART ready\r\n").await.unwrap(); // add this line

    let mut press_count: u32 = 0;

    loop {
        // Suspends the task here until a rising edge (button press) is detected.
        // No polling, no busy-wait — the EXTI peripheral wakes this task.
        button.wait_for_rising_edge().await;

        press_count += 1;
        info!("Button pressed! Count = {}", press_count);

        // Format a message into a stack buffer and send it over UART
        let mut buf = [0u8; 64];
        let msg = format_press_msg(&mut buf, press_count);
        uart_tx.write(msg).await.unwrap();

        // Visual feedback
        led.set_high();
        Timer::after_millis(100).await;
        led.set_low();
    }
}

/// Writes a human-readable message into `buf` and returns the filled slice.
fn format_press_msg(buf: &mut [u8; 64], count: u32) -> &[u8] {
    // no_std string formatting via a simple byte writer
    let mut cursor = 0usize;
    let prefix = b"Button pressed! Count = ";
    buf[..prefix.len()].copy_from_slice(prefix);
    cursor += prefix.len();

    // Write the decimal digits of `count`
    let mut tmp = [0u8; 10];
    let digits = u32_to_decimal(count, &mut tmp);
    buf[cursor..cursor + digits.len()].copy_from_slice(digits);
    cursor += digits.len();

    buf[cursor] = b'\r';
    buf[cursor + 1] = b'\n';
    cursor += 2;

    &buf[..cursor]
}

/// Converts a u32 to decimal ASCII digits, returns a slice into `buf`.
fn u32_to_decimal(mut n: u32, buf: &mut [u8; 10]) -> &[u8] {
    if n == 0 {
        buf[9] = b'0';
        return &buf[9..];
    }
    let mut pos = 10usize;
    while n > 0 {
        pos -= 1;
        buf[pos] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    &buf[pos..]
}
