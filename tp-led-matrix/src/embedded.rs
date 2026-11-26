use crate::{Color, Image};
use core::convert::Infallible;
use embedded_graphics::{pixelcolor::Rgb888, prelude::*};

impl From<Rgb888> for Color {
    fn from(c: Rgb888) -> Self {
        Color {
            r: c.r(),
            g: c.g(),
            b: c.b(),
        }
    }
}

impl OriginDimensions for Image {
    fn size(&self) -> Size {
        Size::new(8, 8)
    }
}

impl DrawTarget for Image {
    type Color = Rgb888;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(coord, color) in pixels {
            let x = coord.x;
            let y = coord.y;
            if x >= 0 && y >= 0 && x < 8 && y < 8 {
                let x = x as usize;
                let y = y as usize;
                self[(y, x)] = color.into();
            }
        }

        Ok(())
    }
}
