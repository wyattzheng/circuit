use circuit_core::{Circuit, Result, Var};
use circuit_elements::{
    Inductor, MutualInductance, Resistor, VoltageSource, Winding,
    radio::{IF_HZ, IfTransformer},
};
use circuit_solver::Solver;

fn stage(index: usize, load: f64) -> Result<Solver> {
    let mut c = Circuit::new();
    c.add("source", VoltageSource(0.), ["tap", "0"])?;
    c.add(
        "T",
        IfTransformer::stage(index, 3, 76.)?.into_element()?,
        ["tap", "0", "det", "0"],
    )?;
    c.add("load", Resistor(load), ["det", "0"])?;
    Solver::compile(&c)
}

#[test]
fn compare_with_original_am_bench_at_three_frequencies() -> Result<()> {
    // Unit phasor at the tap. Old Solver.ac, secondary voltage magnitude.
    let oracle = [
        [
            [
                0.07322002187957029,
                0.07322305091361955,
                0.07322608194422713,
            ],
            [0.0740686094491124, 0.07407172654660998, 0.07407484663970314],
        ],
        [
            [
                0.11172033774253924,
                0.11172726489875363,
                0.11173412787487016,
            ],
            [
                0.11307594882791665,
                0.11308305280774954,
                0.11309009323026216,
            ],
        ],
        [
            [0.4643803272526554, 0.46434292222623264, 0.46430362173737655],
            [0.49717126613866985, 0.49720546133028104, 0.4972390367826138],
        ],
    ];
    for (i, loads) in oracle.iter().enumerate() {
        for (expected, r) in loads.iter().zip([100., 1e10]) {
            let s = stage(i + 1, r)?;
            for (&target, hz) in expected.iter().zip([446e3, 455e3, 464e3]) {
                let v = s.ac(hz, "source", &Var::voltage("det"))?.magnitude();
                assert!((v - target).abs() < 1e-11, "{v} vs {target}");
            }
        }
    }
    Ok(())
}

#[test]
fn input_power_equals_load_plus_winding_losses() -> Result<()> {
    for load in [100., 1e10] {
        let s = stage(1, load)?;
        let amps = |id: &str| s.ac(IF_HZ, "source", &Var::Current(id.to_owned()));
        let pin = -amps("source")?.re;
        let mut power = s
            .ac(IF_HZ, "source", &Var::voltage("det"))?
            .magnitude()
            .powi(2)
            / load;
        for id in ["T/L12", "T/L23", "T/L46"] {
            let r = s
                .circuit()
                .get(id)
                .unwrap()
                .feature::<Winding>()
                .unwrap()
                .ohms;
            power += amps(id)?.magnitude().powi(2) * r;
        }
        assert!((pin - power).abs() < pin * 1e-9);
    }
    Ok(())
}

#[test]
fn repeated_transformers_keep_private_branches_isolated() -> Result<()> {
    let can = IfTransformer::stage(2, 2, 76.)?.into_element()?;
    let mut c = Circuit::new();
    c.add("V", VoltageSource(0.), ["in", "0"])?;
    c.add("A", can.clone(), ["in", "0", "a", "0"])?;
    c.add("B", can, ["0", "0", "b", "0"])?;
    let s = Solver::compile(&c)?;
    assert!(s.ac(IF_HZ, "V", &Var::voltage("a"))?.magnitude() > 0.4);
    assert_eq!(s.ac(IF_HZ, "V", &Var::voltage("b"))?.magnitude(), 0.);
    assert_eq!(
        s.circuit().get("B/Mpp").unwrap().pins,
        [Var::Current("B/L12".into()), Var::Current("B/L23".into())]
    );
    Ok(())
}

#[test]
fn branch_references_and_passivity_are_validated() -> Result<()> {
    for (a, b, m) in [
        ("A", "missing", 0.2),
        ("A", "A", 0.1),
        ("A", "B", 1.01),
        ("A", "R", 0.1),
    ] {
        let mut c = Circuit::new();
        c.add("A", Inductor(1.), ["a", "0"])?;
        c.add("B", Inductor(1.), ["b", "0"])?;
        c.add("R", Resistor(1.), ["b", "0"])?;
        c.add("M", MutualInductance(m), [a, b])?;
        assert!(c.expand().is_err());
    }
    let mut t = IfTransformer::stage(1, 1, 76.)?;
    t.k = 0.9999;
    assert!(t.circuit().is_err());
    Ok(())
}
