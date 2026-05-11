#![no_std]
#![no_main]

// the embassy executor run time
use embassy_executor::Spawner;
use embassy_stm32::bind_interrupts;
use embassy_stm32::usart::Config;
use embassy_stm32::usart::Uart;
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

    loop {
        usart.write(b"helo\r\n").await.unwrap();
    }
}
