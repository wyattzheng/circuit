use circuit_core::{Circuit, Point, Result};
use circuit_elements::{Capacitor, Contact, Pin, Resistor, Socket, VoltageSource};

pub const PITCH: f64 = 2.54;
pub const SUPPLY: Point = Point(-53., 0., 0.);
pub const BOARD: Point = Point(18., 0., 0.);
pub fn hole(col: i32, row: char) -> Point {
    let row = row as i32 - 'a' as i32;
    BOARD
        + Point(
            (col as f64 - 53.5) * PITCH,
            0.,
            (row as f64 - 4.5 + if row < 5 { -1. } else { 1. }) * PITCH,
        )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub depth_mm: f64,
    pub r1: f64,
    pub r2: f64,
    pub capacitance: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            depth_mm: 4.,
            r1: 1000.,
            r2: 1000.,
            capacitance: 1e-6,
        }
    }
}

impl Settings {
    pub fn build(self) -> Result<Circuit> {
        if !(-6.0..=5.0).contains(&self.depth_mm) {
            return Err("pin outside travel".into());
        }
        let mut c = Circuit::new();
        c.place("supply", VoltageSource(6.), ["positive", "0"], SUPPLY)?;
        let socket = hole(50, 'b');
        c.place("50b", Socket::default(), ["input"], socket)?;
        c.place(
            "blue",
            Pin::default(),
            ["positive"],
            socket - Point(0., self.depth_mm, 0.),
        )?;
        c.place("R1", Resistor(self.r1), ["input", "out"], hole(50, 'd'))?;
        c.place("R2", Resistor(self.r2), ["out", "0"], hole(57, 'g'))?;
        c.place(
            "C1",
            Capacitor(self.capacitance),
            ["out", "0"],
            hole(57, 'j'),
        )?;
        c.register(Contact)?;
        Ok(c)
    }
}
