use am_bench::{fixture::Configuration, receiver::Receiver};
fn main() -> Result<(), String> {
    for arg in std::env::args().skip(1) {
        let c = Configuration {
            index: arg[..1].parse().unwrap(),
            open: arg.contains("open"),
            tank: arg.contains("tank"),
            cells: arg.contains("cells"),
            ..Default::default()
        };
        let b = Receiver::new(&c)?;
        let s = &b.solver;
        println!("pole {:?}", s.rightmost_pole());
        println!(
            "{arg} n={} cv={} gain={} vc={} noise={}",
            s.state().len(),
            b.cv,
            b.gain()?,
            s.voltage("c1", "0")?,
            s.equations().noise.len()
        );
    }
    Ok(())
}
