#![no_std]
#![no_main]

// the embassy executor run time
use core::fmt::Write;
use embassy_executor::Spawner;
use embassy_stm32::i2c::I2c;
use embassy_stm32::mode::Async;
use embassy_stm32::usart;
use embassy_stm32::usart::{Config, Uart, UartRx, UartTx};
use embassy_stm32::{bind_interrupts, peripherals};
use heapless::String;
use stm32f4_blink::gps_processing::{self, gpgga_parse};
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

static CHANNEL: Channel<ThreadModeRawMutex, heapless::String<128>, QUEUE_DEPTH> = Channel::new();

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
        .spawn(gps_process_task(usart2_tx, CHANNEL.receiver()))
        .unwrap();
}

// task that constantly sends data over global CHANNEL
// prepares gps sentences
#[embassy_executor::task]
async fn gps_task(
    mut uart: Uart<'static, Async>,
    sender: embassy_sync::channel::Sender<'static, ThreadModeRawMutex, String<128>, QUEUE_DEPTH>,
) {
    let mut line_buf = [0u8; 90];
    // we have to manually check where in the buffer we are
    let mut line_len = 0usize;
    let mut byte = [0u8; 1];

    // let byte_result = uart.read(&mut byte).await.map(|_| byte[0]);

    loop {
        // Read exactly one byte at a time
        let byte = uart.read(&mut byte).await.map(|_| byte[0]);
        let nmea_sentence_opt = gps_processing::nmea_sentence(&mut line_buf, &mut line_len, byte);

        // if we recieved a sentence send data over channel
        if let Some(nmea_sentence) = nmea_sentence_opt {
            // convert to &str
            // if it fails we begin loop again
            let Ok(sentence) = core::str::from_utf8(&nmea_sentence) else {
                continue;
            };
            // strip null padding
            sentence.trim_matches('\0');

            if sentence.starts_with("$GPGGA") {
                if let Some(data) = gpgga_parse(sentence) {
                    // send data over channel
                    // format relevant data into string
                    let mut buf = heapless::String::<128>::new();
                    write!(
                        buf,
                        "lat: {:?}, lon: {:?}\r\n",
                        data.latitude, data.longitude
                    );
                    sender.send(buf).await;
                }
            }
        }
    }
}

/// Consumer: receives messages from the channel, writes to USART2
#[embassy_executor::task]
async fn gps_process_task(
    mut tx: UartTx<'static, Async>,
    receiver: embassy_sync::channel::Receiver<
        'static,
        ThreadModeRawMutex,
        String<128>,
        QUEUE_DEPTH,
    >,
) {
    loop {
        let msg = receiver.receive().await;

        // print the single message
        let _ = tx.write(msg.as_bytes()).await;
    }
}
