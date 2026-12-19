//! The host transfers one contiguous array per attribute and never calls per pixel.
use circuit_core::{ClockedElement, DisplayState, Surface};
use circuit_elements::instruments::{Backlight, PanelDrive, PanelSettings, PanelState, Scan, Tft};
use std::cell::RefCell;

struct Transfer {
    panel: Tft,
    state: PanelState,
    words: Vec<u16>,
    parameters: [f64; 22],
}
thread_local! {
    static TRANSFER: RefCell<Option<Transfer>>=const{RefCell::new(None)};
}

#[unsafe(no_mangle)]
pub extern "C" fn prepare(width: usize, height: usize) -> bool {
    let surface = Surface { width, height };
    TRANSFER.with_borrow_mut(|slot| {
        if slot.as_ref().is_some_and(|t| t.panel.surface == surface) {
            return true;
        }
        let Ok(state) = PanelState::new(surface) else {
            return false;
        };
        *slot = Some(Transfer {
            panel: Tft { surface },
            state,
            words: vec![0; width * height],
            parameters: [0.; 22],
        });
        true
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn address(index: u32) -> usize {
    TRANSFER.with_borrow(|slot| {
        let Some(t) = slot else { return 0 };
        let s = &t.state;
        match index {
            0 => t.parameters.as_ptr() as usize,
            1 => t.words.as_ptr() as usize,
            2 => s.voltage.as_ptr() as usize,
            3 => s.transmission.as_ptr() as usize,
            4 => s.row_pc.as_ptr() as usize,
            5 => s.drive.as_ptr() as usize,
            6 => s.pixels().rgba.as_ptr() as usize,
            _ => 0,
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn advance(mode: u32) -> bool {
    TRANSFER.with_borrow_mut(|slot| {
        let Some(t) = slot else { return false };
        let p = &mut t.parameters;
        let settings = PanelSettings {
            hz: p[0],
            pf: p[1],
            leak_tohm: p[2],
            response_ms: p[3],
            duty: p[4],
            vdd: p[5],
            on_kohm: p[6],
            lamp_v: p[7],
            lamp: Backlight {
                current: p[8],
                vf: p[9],
                slope: p[10],
                knee: p[11],
            },
        };
        let s = &mut t.state;
        s.frames = p[12] as u32;
        s.line = p[13] as usize;
        s.phase = p[14];
        s.hold = p[16];
        let scan = match mode {
            0 => Scan::Warm(p[15] as u32),
            1 => Scan::Frame,
            2 => Scan::Elapsed(p[15]),
            _ => return false,
        };
        if t.panel
            .advance(
                s,
                PanelDrive {
                    words: &t.words,
                    settings,
                    scan,
                },
            )
            .is_err()
        {
            return false;
        }
        p[12] = s.frames as f64;
        p[13] = s.line as f64;
        p[14] = s.phase;
        p[16] = s.hold;
        p[17] = s.light.amps;
        p[18] = s.light.volts;
        p[19] = s.light.relative;
        p[20] = s.mean_ua;
        true
    })
}

thread_local! {
    static FRAMING:RefCell<[f64;6]>=const{RefCell::new([0.;6])};
}
#[unsafe(no_mangle)]
pub extern "C" fn overview(aspect: f64, supply_x: f64) -> *const f64 {
    let f = crate::framing::overview(aspect, supply_x);
    FRAMING.with_borrow_mut(|a| {
        *a = [
            f.eye.0, f.eye.1, f.eye.2, f.target.0, f.target.1, f.target.2,
        ];
        a.as_ptr()
    })
}
mod transformer;
