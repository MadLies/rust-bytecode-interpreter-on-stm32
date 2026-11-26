#![no_std]
#![no_main]

//use cortex_m_rt::entry;
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_executor::task;
use embassy_stm32 as _; // Links Embassy (provides the vector table)
use embassy_stm32::Config;
use embassy_stm32::bind_interrupts;
use embassy_stm32::gpio::*;
use embassy_stm32::peripherals::*;
use embassy_stm32::rcc::*;
use embassy_stm32::usart;
use embassy_stm32::usart::{Uart, UartRx, UartTx};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::channel::Sender;
use interpreter::Machine;
//use embassy_sync::mutex::Mutex;
use embassy_executor::InterruptExecutor;
use embassy_stm32::interrupt;
use embassy_stm32::interrupt::InterruptExt;
use embassy_stm32::interrupt::Priority;
use embassy_stm32::mode::Async;
use embassy_sync::blocking_mutex::raw::ThreadModeRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::Instant;
use embassy_time::{Duration, Ticker, Timer};
use embedded_graphics::{mono_font::MonoTextStyle, pixelcolor::Rgb888, prelude::*, text::Text};
use futures::FutureExt;
use heapless::box_pool;
use heapless::pool::boxed::{Box, BoxBlock};
use ibm437::IBM437_8X8_REGULAR;
use panic_probe as _;
use tp_led_matrix::Matrix;
use tp_led_matrix::{Color, Image};

box_pool!(POOL: Image);
static DISPLAY_EXECUTOR: InterruptExecutor = InterruptExecutor::new();
//static IMAGE: Mutex<ThreadModeRawMutex, Image> = Mutex::new(Image::new_solid(Color::WHITE));
static NEXT_IMAGE: Signal<CriticalSectionRawMutex, Box<POOL>> = Signal::new();
static NEW_IMAGE_RECEIVED: Signal<ThreadModeRawMutex, Instant> = Signal::new();
static PROGRAM: &[u8] = include_bytes!("../../vm/examples/hello_world.bin");
static VM_TX_CHANNEL: Channel<ThreadModeRawMutex, u8, 256> = Channel::new();
#[embassy_executor::main]
async fn main(spawner: Spawner) {
    defmt::info!("defmt correctly initialized");

    // Setup the clocks at 80MHz using MSI, stabilized by the LSE:
    // 4MHz (MSI) / 1 * 40 / 2 = 80MHz. The flash wait
    // states will be configured accordingly.
    let mut config = Config::default();
    config.rcc.msi = Some(MSIRange::RANGE4M); // MSI at 4MHz
    config.rcc.ls = LsConfig::default_lse(); // LSE at 32.768kHz
    config.rcc.pll = Some(Pll {
        source: PllSource::MSI,  // 4MHz
        prediv: PllPreDiv::DIV1, // 4MHz / 1 = 4MHz
        mul: PllMul::MUL40,      // 4MHz / 1 * 40 = 160MHz
        divp: None,
        divq: None,
        divr: Some(PllRDiv::DIV2), // 4MHz / 1 * 40 / 2 = 80MHz
    });
    config.rcc.sys = Sysclk::PLL1_R;

    let p = embassy_stm32::init(config);

    unsafe {
        #[expect(clippy::declare_interior_mutable_const)]
        const BLOCK: BoxBlock<Image> = BoxBlock::new();
        static mut MEMORY: [BoxBlock<Image>; 3] = [BLOCK; 3];
        #[expect(static_mut_refs)]
        for block in &mut MEMORY {
            POOL.manage(block);
        }
    }

    let matrix = Matrix::new(
        p.PA2, p.PA3, p.PA4, p.PA5, p.PA6, p.PA7, p.PA15, p.PB0, p.PB1, p.PB2, p.PC3, p.PC4, p.PC5,
    )
    .await;

    let irq = interrupt::UART4;
    irq.set_priority(Priority::P6);
    let display_spawner = DISPLAY_EXECUTOR.start(irq);

    spawner.spawn(blinker(p.PB14)).unwrap();
    display_spawner.spawn(display_task(matrix)).unwrap();

    let mut uart_config = usart::Config::default();
    uart_config.baudrate = 38400;

    let uart = Uart::new(
        p.USART1,
        p.PB7,
        p.PB6,
        Irqs,
        p.DMA1_CH4,
        p.DMA1_CH5,
        uart_config,
    )
    .unwrap();
    let (uart_tx, uart_rx) = uart.split();

    spawner.spawn(serial_receiver(uart_rx)).unwrap();
    spawner.spawn(vm_serial_tx(uart_tx)).unwrap();
    spawner.spawn(vm_runner(VM_TX_CHANNEL.sender())).unwrap();
    defmt::info!("Program started");
    let img = POOL.alloc(Image::gradient(Color::RED)).ok().unwrap();

    spawner.spawn(screensaver_task()).unwrap();

    NEXT_IMAGE.signal(img);

    //Test Desing RGB
    //spawner.spawn(image_animator_task()).unwrap();

    //Test Pool
    /*   loop {
        let img = POOL.alloc(Image::gradient(Color::RED)).ok().unwrap();
        NEXT_IMAGE.signal(img);
        Timer::after(Duration::from_secs(1)).await;
        let img = POOL.alloc(Image::gradient(Color::GREEN)).ok().unwrap();
        NEXT_IMAGE.signal(img);
        Timer::after(Duration::from_secs(1)).await;
    }*/
}

#[task]
async fn blinker(led_pin: PB14) {
    let mut led = Output::new(led_pin, Level::Low, Speed::Low);

    loop {
        for _ in 0..3 {
            led.set_high();
            Timer::after_millis(100).await;

            led.set_low();
            Timer::after_millis(100).await;
        }
        Timer::after_millis(1000).await;
    }
}

#[task]
async fn display_task(mut matrix: Matrix<'static>) {
    let mut ticker = Ticker::every(Duration::from_hz(640));
    let mut image = NEXT_IMAGE.wait().await;

    loop {
        matrix.display_image(&image, &mut ticker).await;
        if let Some(new_image) = NEXT_IMAGE.wait().now_or_never() {
            image = new_image;
        }
    }
}

#[task]
async fn image_animator_task() {
    let mut state = 0;

    loop {
        Timer::after(Duration::from_secs(1)).await;

        let image = match state {
            0 => POOL.alloc(Image::gradient(Color::RED)),
            1 => POOL.alloc(Image::gradient(Color::GREEN)),
            _ => POOL.alloc(Image::gradient(Color::BLUE)),
        }
        .ok()
        .expect("POOL exhausted");
        NEXT_IMAGE.signal(image);

        state = (state + 1) % 3;
    }
}

#[task]
async fn serial_receiver(mut uart_rx: UartRx<'static, Async>) {
    let mut marker = [0u8; 1];
    loop {
        loop {
            uart_rx.read(&mut marker).await.unwrap();

            if marker[0] == 0xff {
                defmt::info!("marker received");
                break;
            }
        }

        let mut image = POOL.alloc(Image::default()).ok().expect("POOL exhausted");

        let buf = image.as_mut();
        uart_rx.read(buf).await.unwrap();

        NEW_IMAGE_RECEIVED.signal(Instant::now());
        NEXT_IMAGE.signal(image);
    }
}

#[task]
async fn vm_serial_tx(mut uart_tx: UartTx<'static, Async>) {
    let receiver = VM_TX_CHANNEL.receiver();

    loop {
        let byte = receiver.receive().await;
        uart_tx.write(&[byte]).await.unwrap();
    }
}

#[task]
async fn vm_runner(sender: Sender<'static, ThreadModeRawMutex, u8, 256>) {
    const BUDGET: u32 = 50;

    //defmt::info!("vm_runner started");

    loop {
        //defmt::info!("creating machine");

        let mut machine = match Machine::new(PROGRAM) {
            Ok(machine) => {
                //defmt::info!("machine created");
                machine
            }
            Err(_) => {
               // defmt::info!("machine creation failed");
                Timer::after_millis(1000).await;
                continue;
            }
        };

        loop {
            let mut out_buf = [0u8; 64];

            match machine.run_budget_on(&mut out_buf, BUDGET) {
                Ok((exited, n)) => {
                    //defmt::info!("budget done, exited={}, n={}", exited, n);
                    //if n > 0 {
                        //defmt::info!("VM produced {} bytes", n);
                    //}

                    for byte in &out_buf[..n] {
                        sender.send(*byte).await;
                    }

                    if exited {
                        //defmt::info!("VM exited");
                        break;
                    }
                }

            Err(e) => {
                defmt::info!("VM error: {:?}", defmt::Debug2Format(&e));
                break;
            }
            }

            Timer::after_millis(0).await;
        }

        Timer::after_millis(1000).await;
    }
}
#[task]
async fn screensaver_task() {
    let text_str = "Hello 4SE02";
    let style = MonoTextStyle::new(&IBM437_8X8_REGULAR, Rgb888::MAGENTA);

    let mut offset: i32 = 8;

    loop {
        if let Some(last_time) = NEW_IMAGE_RECEIVED.wait().now_or_never() {
            let deadline = last_time + Duration::from_secs(1);
            Timer::at(deadline).await;
            offset = 8;
            continue;
        }
        let mut image = POOL.alloc(Image::default()).ok().expect("POOL exhausted");

        let text = Text::new(text_str, Point::new(offset, 7), style);
        let bbox = text.bounding_box();
        text.draw(&mut *image).unwrap();
        NEXT_IMAGE.signal(image);
        offset -= 1;

        if bbox.bottom_right().unwrap().x < 0 {
            offset = 8;
        }

        Timer::after(Duration::from_millis(60)).await;
    }
}

bind_interrupts!(struct Irqs {
    USART1 => usart::InterruptHandler<USART1>;
});

#[interrupt]
unsafe fn UART4() {
    unsafe {
        DISPLAY_EXECUTOR.on_interrupt();
    }
}
