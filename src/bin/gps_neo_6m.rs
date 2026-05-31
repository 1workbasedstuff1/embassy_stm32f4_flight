#![no_std]
#![no_main]

// the embassy executor run time
use embassy_executor::Spawner;
use embassy_stm32::i2c::I2c;
use embassy_stm32::mode::Async;
use embassy_stm32::usart;
use embassy_stm32::usart::{Config, Uart, UartRx, UartTx};
use embassy_stm32::{bind_interrupts, peripherals};
use heapless::String;
use {defmt_rtt as _, panic_probe as _};

// needed for producer consumer pattern
use embassy_sync::{blocking_mutex::raw::ThreadModeRawMutex, channel::Channel};

// needed for "thread" tasking
use embassy_futures::join::join;

bind_interrupts!(
    struct Irqs {
        // USART2 DMA bindings
        USART2 => embassy_stm32::usart::InterruptHandler<embassy_stm32::peripherals::USART2>;
        DMA1_STREAM5 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA1_CH5>;
        DMA1_STREAM6 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA1_CH6>;

        USART1 => embassy_stm32::usart::InterruptHandler<embassy_stm32::peripherals::USART1>;
        DMA2_STREAM7 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA2_CH7>;
        DMA2_STREAM5 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA2_CH5>;

    }
);

const MSG_LEN: usize = 128;
const QUEUE_DEPTH: usize = 4;

static CHANNEL: Channel<ThreadModeRawMutex, [u8; MSG_LEN], QUEUE_DEPTH> = Channel::new();

// have to add macro and add argument
#[embassy_executor::main]
async fn main(spawner: Spawner) {
    // spawn in peripherals similar to PAC

    let p = embassy_stm32::init(Default::default());
    // this will send data over usb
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

    // split for produces consumer pattern
    // only need tx for consumer
    let (usart2_tx, usart2_rx) = usart.split();

    let mut bdrt9600 = Config::default();
    bdrt9600.baudrate = 9600;
    // this uses usart1 PA9 tx, PA10 rx
    // must use different RX to PA2/PA3 as this is on STLINK
    let mut gps_uart = Uart::new(
        p.USART1, p.PA10,     //rx capable pin
        p.PA9,      //tx capable pin
        p.DMA2_CH7, // tx_dma DMA2 stream 7 channel 4
        p.DMA2_CH5, // rx_dma ST5 CH4 (confusingly CH5 is STREAM 5)
        Irqs, bdrt9600,
    )
    .unwrap();

    spawner.spawn(gps_task(gps_uart, CHANNEL.sender())).unwrap();
    spawner
        .spawn(print_task(usart2_tx, CHANNEL.receiver()))
        .unwrap();
}

// task that constantly sends data over global CHANNEL
#[embassy_executor::task]
async fn gps_task(
    mut uart: Uart<'static, Async>,
    sender: embassy_sync::channel::Sender<'static, ThreadModeRawMutex, [u8; MSG_LEN], QUEUE_DEPTH>,
) {
    let mut buf = [0u8; MSG_LEN];
    loop {
        // Read until newline — adjust to your GPS framing
        // reads into local buffer
        match uart.read_until_idle(&mut buf).await {
            Ok(n) if n > 0 => {
                let mut msg = [0u8; MSG_LEN];
                msg[..n].copy_from_slice(&buf[..n]);
                // send() will await if the queue is full
                sender.send(msg).await;
            }
            _ => {}
        }
    }
}

/// Consumer: receives messages from the channel, writes to USART2
#[embassy_executor::task]
async fn print_task(
    mut tx: UartTx<'static, Async>,
    receiver: embassy_sync::channel::Receiver<
        'static,
        ThreadModeRawMutex,
        [u8; MSG_LEN],
        QUEUE_DEPTH,
    >,
) {
    loop {
        // Await blocks here until the GPS task sends something
        let msg = receiver.receive().await;

        // Find actual message length (trim null padding)
        let len = msg.iter().position(|&b| b == 0).unwrap_or(MSG_LEN);

        if let Err(e) = tx.write(&msg[..len]).await {
            defmt::error!("USART2 write error: {:?}", e);
        }
    }
}
