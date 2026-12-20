//! Simulated node voltages, channel-major little-endian f64, relative to DC.
//! After the 16-output-period FIR there are 199984 values in each row.
pub const PROBES: [(&str, &str); 9] = [
    ("power/dp/sw", "0"),
    ("P39", "G35"),
    ("van", "vac"),
    ("couple1", "guard"),
    ("b1", "guard"),
    ("c1", "guard"),
    ("c2", "guard"),
    ("bench_output", "G52"),
    ("c2", "G52"),
];
pub const RATE: f64 = 12.5e6;
pub const MS: f64 = 16.;
pub const FIR_SPAN: usize = 16;
