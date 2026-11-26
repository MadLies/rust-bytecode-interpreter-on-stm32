use crate::gamma;
use core::ops::Div;
use core::ops::Index;
use core::ops::IndexMut;
use core::ops::Mul;
use micromath::F32Ext as _;

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const RED: Color = Color { r: 255, g: 0, b: 0 };
    pub const GREEN: Color = Color { r: 0, g: 255, b: 0 };
    pub const BLUE: Color = Color { r: 0, g: 0, b: 255 };
    pub const BLACK: Color = Color { r: 0, g: 0, b: 0 };
    pub const WHITE: Color = Color {
        r: 255,
        g: 255,
        b: 255,
    };

    pub fn new(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b }
    }

    pub fn gamma_correct(&self) -> Self {
        Self {
            r: gamma::gamma_correct(self.r),
            g: gamma::gamma_correct(self.g),
            b: gamma::gamma_correct(self.b),
        }
    }
}

impl Mul<f32> for Color {
    type Output = Color;

    fn mul(self, factor: f32) -> Self::Output {
        fn scale(c: u8, factor: f32) -> u8 {
            ((c as f32) * factor).round().clamp(0.0, 255.0) as u8
        }

        Color {
            r: scale(self.r, factor),
            g: scale(self.g, factor),
            b: scale(self.b, factor),
        }
    }
}

impl Div<f32> for Color {
    type Output = Color;

    fn div(self, factor: f32) -> Self::Output {
        self * (1.0 / factor)
    }
}

#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct Image([Color; 64]);

impl Image {
    pub const fn new_solid(color: Color) -> Self {
        Image([color; 64])
    }

    pub fn row(&self, row: usize) -> &[Color] {
        &self.0[row * 8..(row + 1) * 8]
    }

    pub fn gradient(color: Color) -> Self {
        let mut image = Image::default();
        for i in 0..8 {
            for j in 0..8 {
                let brightness = (1 + i * i + j) as f32;
                image[(i, j)] = color / brightness;
            }
        }
        image
    }
}

impl Default for Image {
    fn default() -> Self {
        Self::new_solid(Color::default())
    }
}

impl Index<(usize, usize)> for Image {
    type Output = Color;

    fn index(&self, index: (usize, usize)) -> &Self::Output {
        let (row, col) = index;
        let idx = row * 8 + col;
        &self.0[idx]
    }
}

impl IndexMut<(usize, usize)> for Image {
    fn index_mut(&mut self, index: (usize, usize)) -> &mut Self::Output {
        let (row, col) = index;
        let idx = row * 8 + col;

        &mut self.0[idx]
    }
}

impl AsRef<[u8; 192]> for Image {
    fn as_ref(&self) -> &[u8; 192] {
        unsafe { core::mem::transmute(self) }
    }
}

impl AsMut<[u8; 192]> for Image {
    fn as_mut(&mut self) -> &mut [u8; 192] {
        unsafe { core::mem::transmute(self) }
    }
}
