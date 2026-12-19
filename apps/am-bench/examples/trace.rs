use am_bench::{capture::Capture, fixture::Configuration};
fn main() -> Result<(), String> {
    for i in std::env::args().skip(1) {
        let mut c = Capture::new(&Configuration {
            index: i.parse().unwrap(),
            ..Default::default()
        })?;
        for _ in 0..2 {
            c.advance()?;
            println!(
                "{i} {} {:?} {:?} {:?}",
                c.seq,
                &c.traces[..4],
                &c.traces[50000..50004],
                c.displays.meter
            )
        }
    }
    Ok(())
}
