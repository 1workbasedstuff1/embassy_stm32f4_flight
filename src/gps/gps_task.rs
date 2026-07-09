use crate::gps::{self, gpgga_parse, gpgsa_parse};
use crate::sensor_data::SensorMessage;
use embassy_stm32::mode::Async;
use embassy_stm32::usart::Uart;
use {defmt_rtt as _, panic_probe as _};

const QUEUE_DEPTH: usize = 4;
// needed for producer consumer pattern
use embassy_sync::blocking_mutex::raw::ThreadModeRawMutex;

// needed for "thread" tasking

// task that constantly sends data over global CHANNEL
// prepares gps sentences
#[embassy_executor::task]
pub async fn gps_producer(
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
