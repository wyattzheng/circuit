//! Local cold-start records are produced by the same Rust model used by the worker.
use am_bench::{capture::Capture, fixture::Configuration};
use std::fs;
fn main() -> Result<(), String> {
    for arg in std::env::args().skip(1) {
        let i = arg.parse::<usize>().unwrap();
        let mut c = Capture::new(&Configuration {
            index: i,
            ..Default::default()
        })?;
        c.advance()?;
        let dir = std::path::PathBuf::from(
            std::env::var_os("BENCH_CACHE").unwrap_or_else(|| "target/am-records".into()),
        );
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        fs::write(dir.join(format!("{i}.adc")), c.packet()?).map_err(|e| e.to_string())?;
        eprintln!(
            "board {i} acquired {} samples",
            c.record.as_ref().unwrap().codes.len()
        );
    }
    Ok(())
}
