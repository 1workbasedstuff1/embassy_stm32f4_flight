#![no_std]
#![no_main]

// the embassy executor run time
use core::fmt::Write;
use embassy_executor::Spawner;
use embassy_stm32::bind_interrupts;
use embassy_stm32::mode::Async;
use embassy_stm32::usart::{Config, Uart, UartTx};
use flight_controller::gps::gps_task::gps_producer;
use flight_controller::gps::Wgs84;
use flight_controller::gps::{self, gpgga_parse, gpgsa_parse};
use flight_controller::sensor_data::SensorMessage;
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

static CHANNEL: Channel<ThreadModeRawMutex, SensorMessage, QUEUE_DEPTH> = Channel::new();

// fast sqrt
// new type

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

    spawner
        .spawn(gps_producer(gps_uart, CHANNEL.sender()))
        .unwrap();
    spawner
        .spawn(sensor_kalman(usart2_tx, CHANNEL.receiver()))
        .unwrap();
}

// task that constantly sends data over global CHANNEL
// prepares gps sentences
#[embassy_executor::task]
async fn gps_task(
    mut uart: Uart<'static, Async>,
    sender: embassy_sync::channel::Sender<'static, ThreadModeRawMutex, SensorMessage, QUEUE_DEPTH>,
) {
    let mut line_buf = [0u8; 90];
    // we have to manually check where in the buffer we are
    let mut line_len = 0usize;
    let mut byte = [0u8; 1];

    let mut gps_data = gps::PartialGPSData::default();

    // let byte_result = uart.read(&mut byte).await.map(|_| byte[0]);

    loop {
        // Read exactly one byte at a time
        let byte = uart.read(&mut byte).await.map(|_| byte[0]);
        let nmea_sentence_opt = gps::nmea_sentence(&mut line_buf, &mut line_len, byte);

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
                    gps_data.latitude = data.latitude;
                    gps_data.longitude = data.longitude;
                    gps_data.altitude = data.altitude;
                }
            }

            if sentence.starts_with("$GPGSA") {
                if let Some(data) = gpgsa_parse(sentence) {
                    gps_data.hdop = data.hdop;
                    gps_data.vdop = data.vdop;
                    gps_data.pdop = data.pdop;
                }
            }
        }

        // possible error here
        // because it will only update value once all fields have
        // been reset
        // try_complete resets gps_data to None again
        if let Some(gps_cmplt) = gps_data.try_complete() {
            let gps = SensorMessage::Gps(gps_cmplt);
            sender.send(gps).await;
        }
    }
}

/// Consumer: receives messages from the channel, writes to USART2
#[embassy_executor::task]
async fn sensor_kalman(
    mut tx: UartTx<'static, Async>,
    receiver: embassy_sync::channel::Receiver<
        'static,
        ThreadModeRawMutex,
        SensorMessage,
        QUEUE_DEPTH,
    >,
) {
    loop {
        let msg = receiver.receive().await;

        // print the single message
        let msg: String<128> = match msg {
            SensorMessage::Gps(gps) => {
                let mut buf = heapless::String::<128>::new();
                let wsg84 = Wgs84::new(gps.latitude, gps.longitude, gps.altitude).unwrap();
                // let it know that ecef is implemented
                let ecef = wsg84.to_ecef::<f32>();

                // WARN: this is implicitly converting to our start location
                // we should actually implement this upon instantiation
                let ned = ecef.to_ned::<f32>();

                // let sqrt = f32::sqrt(gps.latitude);
                // write!(buf, "lat {}, sqrt {}\r\n", gps.latitude, sqrt);
                write!(buf, "x: {}, y: {}, z: {}\r\n", ned.x, ned.y, ned.z);
                buf
            }
        };
        let _ = tx.write(msg.as_bytes()).await;
    }
}
