use am_bench::{fixture::Configuration, receiver::Receiver};
fn main() -> Result<(), String> {
    let len = std::env::var("PCM_SAMPLES").map_or(65536, |s| s.parse().unwrap());
    for a in std::env::args().skip(1) {
        let i = a.parse().unwrap();
        let r = Receiver::new(&Configuration {
            index: i,
            ..Default::default()
        })?;
        let audio = r.sound(len)?;
        let dir = std::path::PathBuf::from(
            std::env::var_os("BENCH_CACHE").unwrap_or_else(|| "target/am-records".into()),
        );
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(
            dir.join(format!("{i}.pcm")),
            audio
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect::<Vec<_>>(),
        )
        .map_err(|e| e.to_string())?;
        println!(
            "board {i} {len} frames peak {} Pa",
            audio.iter().map(|v| v.abs()).fold(0., f32::max)
        );
    }
    Ok(())
}
