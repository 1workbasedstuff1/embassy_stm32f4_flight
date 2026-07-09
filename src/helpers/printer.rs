use embassy_stm32::{mode::Async, usart::UartTx};
use embassy_sync::{blocking_mutex::raw::ThreadModeRawMutex, channel::Receiver};
use heapless::String;

#[embassy_executor::task]
pub async fn print_consumer(
    mut tx: UartTx<'static, Async>,
    reciever: Receiver<'static, ThreadModeRawMutex, String<128>, 4>,
) {
    loop {
        // wait for message arrival to wake up
        let msg = reciever.receive().await;
        tx.write(msg.as_bytes()).await.unwrap();
    }
}
