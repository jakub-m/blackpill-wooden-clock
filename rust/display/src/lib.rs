#![no_std]

#[cfg(test)]
mod lib_test_std;

#[derive(Debug, Copy, Clone)]
struct XY {
    x: u8,
    y: u8,
}

impl XY {
    fn new(x: u8, y: u8) -> Self {
        Self { x, y }
    }
}
