use crate::{Color, Image};
use embassy_stm32::gpio::*;
use embassy_stm32::peripherals::*;
//use embassy_time::Delay;
//use embedded_hal::delay::DelayNs as _;
use embassy_time::{Ticker, Timer};
pub struct Matrix<'a> {
    sb: Output<'a>,
    lat: Output<'a>,
    rst: Output<'a>,
    sck: Output<'a>,
    sda: Output<'a>,
    rows: [Output<'a>; 8],
}

impl Matrix<'_> {
    /// Create a new matrix from the control registers and the individual
    /// unconfigured pins. SB and LAT will be set high by default, while
    /// other pins will be set low. After 100ms, RST will be set high, and
    /// the bank 0 will be initialized by calling `init_bank0()` on the
    /// newly constructed structure.
    /// The pins will be set to very high speed mode.
    #[expect(clippy::too_many_arguments)] // Necessary to avoid a Clippy warning
    pub async fn new(
        pa2: PA2,
        pa3: PA3,
        pa4: PA4,
        pa5: PA5,
        pa6: PA6,
        pa7: PA7,
        pa15: PA15,
        pb0: PB0,
        pb1: PB1,
        pb2: PB2,
        pc3: PC3,
        pc4: PC4,
        pc5: PC5,
    ) -> Self {
        // Configure the pins, with the correct speed and their initial state
        let sb = Output::new(pc5, Level::High, Speed::VeryHigh);
        let lat = Output::new(pc4, Level::High, Speed::VeryHigh);
        let rst = Output::new(pc3, Level::Low, Speed::VeryHigh);
        let sck = Output::new(pb1, Level::Low, Speed::VeryHigh);
        let sda = Output::new(pa4, Level::Low, Speed::VeryHigh);
        let rows = [
            Output::new(pb2, Level::Low, Speed::VeryHigh),
            Output::new(pa15, Level::Low, Speed::VeryHigh),
            Output::new(pa2, Level::Low, Speed::VeryHigh),
            Output::new(pa7, Level::Low, Speed::VeryHigh),
            Output::new(pa6, Level::Low, Speed::VeryHigh),
            Output::new(pa5, Level::Low, Speed::VeryHigh),
            Output::new(pb0, Level::Low, Speed::VeryHigh),
            Output::new(pa3, Level::Low, Speed::VeryHigh),
        ];
        let mut matrix = Matrix {
            sb,
            lat,
            rst,
            sck,
            sda,
            rows,
        };

        //Timer ?
        Timer::after_millis(100).await;
        matrix.rst.set_high();
        matrix.init_bank0();
        matrix
    }

    /// Make a brief high pulse of the SCK pin
    fn pulse_sck(&mut self) {
        self.sck.set_low();
        self.sck.set_high();
        self.sck.set_low();
    }

    /// Make a brief low pulse of the LAT pin
    fn pulse_lat(&mut self) {
        self.lat.set_high();
        self.lat.set_low();
        self.lat.set_high();
    }

    /// Send a byte on SDA starting with the MSB and pulse SCK high after each bit
    fn send_byte(&mut self, pixel: u8) {
        for i in (0..8).rev() {
            if ((pixel >> i) & 1) == 0 {
                self.sda.set_low();
            } else {
                self.sda.set_high();
            }
            self.pulse_sck();
        }
    }

    /// Send a full row of bytes in BGR order and pulse LAT low. Gamma correction
    /// must be applied to every pixel before sending them. The previous row must
    /// be deactivated and the new one activated.
    pub fn send_row(&mut self, row: usize, pixels: &[Color]) {
        // deactivate all rows
        if row == 0 {
            self.rows[7].set_low();
        } else {
            self.rows[row - 1].set_low();
        }
        self.rows[row].set_high();
        // send pixelsS
        for pixel in pixels.iter().rev() {
            let gamma_correction = pixel.gamma_correct();
            self.send_byte(gamma_correction.b);
            self.send_byte(gamma_correction.g);
            self.send_byte(gamma_correction.r);
        }
        self.pulse_lat();
    }

    /// Initialize bank0 by temporarily setting SB to low and sending 144 one bits,
    /// pulsing SCK high after each bit and pulsing LAT low at the end. SB is then
    /// restored to high.
    fn init_bank0(&mut self) {
        self.sb.set_low();
        self.sda.set_high();
        for _ in 0..144 {
            self.pulse_sck();
        }
        self.pulse_lat();
        self.sb.set_high();
    }

    /// Display a full image, row by row, as fast as possible.
    pub async fn display_image(&mut self, image: &Image, ticker: &mut Ticker) {
        // Do not forget that image.row(n) gives access to the content of row n,
        // and that self.send_row() uses the same format.
        for row in 0..8 {
            ticker.next().await;
            let pixels = image.row(row);
            self.send_row(row, pixels);
        }
    }
}
