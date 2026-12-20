//! Fixed properties of the measured fixture. Live poses, component values and
//! the display arrays come from the active circuit and its instrument session.
use circuit_core::Surface;
use circuit_elements::instruments::Tft;

// S9018 bench instrument origins, in the breadboard's millimetre frame.
pub const BENCH_SCOPE: [f64; 3] = [-230., 0., 1.];
pub const BENCH_SUPPLY: [f64; 3] = [157., 0., 16.];

pub struct Board {
    pub width_mm: f64,
    pub depth_mm: f64,
    pub pitch_mm: f64,
    pub deck_mm: f64,
    pub columns: usize,
}
impl Board {
    /// Body rows a..j followed by four separate power strips, 50 apertures each.
    pub fn apertures(&self) -> Vec<[f64; 2]> {
        let mut holes = Vec::new();
        for col in 1..=self.columns {
            let x = (col as f64 - (self.columns + 1) as f64 / 2.) * self.pitch_mm;
            for row in [6, 5, 4, 3, 2, -2, -3, -4, -5, -6] {
                holes.push([x, row as f64 * self.pitch_mm]);
            }
            if col >= 3 && col <= self.columns - 2 && (col - 3) % 6 != 5 {
                for row in [-9, -8, 8, 9] {
                    holes.push([x, row as f64 * self.pitch_mm]);
                }
            }
        }
        holes
    }
}

pub struct Rod {
    pub diameter_mm: f64,
    pub length_mm: f64,
    pub primary: usize,
    pub secondary: usize,
}

pub const BOARD: Board = Board {
    width_mm: 166.,
    depth_mm: 55.,
    pitch_mm: 2.54,
    deck_mm: 9.,
    columns: 63,
};
pub const ROD: Rod = Rod {
    diameter_mm: 10.,
    length_mm: 200.,
    primary: 63,
    secondary: 14,
};
pub const SCOPE: Tft = Tft {
    surface: Surface {
        width: 320,
        height: 240,
    },
};
pub const SUPPLY: Tft = Tft {
    surface: Surface {
        width: 160,
        height: 80,
    },
};

#[test]
fn stock_apertures_include_50b() {
    let h = BOARD.apertures();
    assert_eq!(h.len(), 830);
    assert!(h.contains(&[18. * 2.54, 5. * 2.54]));
    assert_eq!(ROD.primary as f64 / ROD.secondary as f64, 4.5);
}
