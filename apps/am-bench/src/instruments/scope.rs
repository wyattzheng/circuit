//! Acquisition memory shared by the live instrument and its offline replay.
use crate::signals::{BLOCK, RATE};
use circuit_core::Result;
use circuit_elements::instruments::{Band, Spectrum};

pub const BNC_DIV: f64 = 0.02;
pub const TIP_DIV: f64 = BNC_DIV * 10.;
const RECORDS: usize = 16;

pub const SPANS: [(&str, f64, f64); 7] = [
    ("am", 0., 2e6),
    ("rf", 954e3, 1026e3),
    ("if", 419e3, 491e3),
    ("af", 0., 20e3),
    ("full", 0., RATE / 2.),
    ("hf", 0., 10e6),
    ("return", 12e6, 22e6),
];
pub fn scope_band(mode: &str) -> Result<Option<Band>> {
    if mode == "time" {
        return Ok(None);
    }
    let (_, start_hz, end_hz) = SPANS
        .into_iter()
        .find(|b| b.0 == mode)
        .ok_or("unknown scope mode")?;
    Ok(Some(Band { start_hz, end_hz }))
}

#[derive(Clone)]
pub struct ScopeMemory {
    pub tip_div: f64,
    seq: usize,
    codes: Vec<i16>,
}
impl Default for ScopeMemory {
    fn default() -> Self {
        Self {
            tip_div: TIP_DIV,
            seq: 0,
            codes: vec![],
        }
    }
}
impl ScopeMemory {
    pub fn for_fixture(f: &crate::fixture::Fixture) -> Self {
        Self {
            tip_div: f.terminals["scope"]["tipDiv"].as_f64().unwrap_or(TIP_DIV),
            ..Default::default()
        }
    }
    pub fn push(&mut self, seq: usize, codes: &[i16]) {
        assert_eq!(codes.len(), BLOCK);
        // A cached first packet may be followed by a fresh solve of packet 1.
        if seq != self.seq + 1 {
            self.codes.clear();
        }
        if self.codes.len() == RECORDS * BLOCK {
            self.codes.drain(..BLOCK);
        }
        self.codes.extend_from_slice(codes);
        self.seq = seq;
    }
    pub fn latest(&self) -> &[i16] {
        &self.codes[self.codes.len() - BLOCK..]
    }
    pub fn spectrum(&self) -> Result<Spectrum> {
        // Entire contiguous records only. Use the largest supported FFT length.
        let count = self.codes.len() / BLOCK;
        let blocks = [16, 10, 8, 5, 4, 2, 1]
            .into_iter()
            .find(|&n| n <= count)
            .ok_or("no samples for FFT")?;
        Spectrum::measure(
            &self.codes[self.codes.len() - blocks * BLOCK..],
            RATE,
            self.tip_div / 32.,
        )
    }
}
#[test]
fn supported_spans() {
    assert!(scope_band("time").unwrap().is_none());
    assert!(scope_band("unknown").is_err());
    for (mode, lo, hi) in SPANS {
        let band = scope_band(mode).unwrap().unwrap();
        assert!(band.start_hz >= 0. && lo < hi && band.end_hz <= RATE / 2.);
    }
}
#[test]
fn replay_does_not_extend_acquisition() {
    let mut ram = ScopeMemory::default();
    let block = vec![0; BLOCK];
    for seq in [1, 1, 2, 3] {
        ram.push(seq, &block);
    }
    assert_eq!(ram.codes.len(), 3 * BLOCK);
    assert_eq!(ram.spectrum().unwrap().bin_hz, 2000.);
    ram.push(5, &block);
    assert_eq!(ram.codes.len(), BLOCK);
    for seq in 6..=24 {
        ram.push(seq, &vec![seq as i16; BLOCK]);
    }
    assert_eq!(ram.codes.len(), RECORDS * BLOCK);
    assert_eq!(ram.codes[0], 9);
    assert_eq!(ram.latest()[0], 24);
    assert_eq!(ram.spectrum().unwrap().bin_hz, 250.);
}
