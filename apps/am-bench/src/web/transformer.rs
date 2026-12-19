//! One transfer per assembly, never per RF step. All strings returned here
//! are fixed identifiers from the Rust model. No user text goes into JSON.
use circuit_core::{Result, Var};
use circuit_elements::{
    Capacitor, MutualInductance, ParasiticCapacitor, Winding,
    radio::{IF_HZ, IF_PORTS, IfTransformer},
};
use std::cell::RefCell;
use std::fmt::Write;

thread_local! {
    static DATA:RefCell<String>=const{RefCell::new(String::new())};
}

fn publish(s: String) -> *const u8 {
    DATA.with_borrow_mut(|slot| {
        *slot = s;
        slot.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn if_bytes() -> usize {
    DATA.with_borrow(String::len)
}

#[unsafe(no_mangle)]
pub extern "C" fn if_stage(stage: usize, count: usize, quality: f64) -> *const u8 {
    let Ok(t) = IfTransformer::stage(stage, count, quality) else {
        return std::ptr::null();
    };
    publish(format!(
        r#"{{"part":"{}","turns":{:?},"q0":{},"q":{},"henry":{},"farad":{},"k":{},"primaryK":{},"stray":{},"secondaryC":{}}}"#,
        t.part, t.turns, t.q0, t.q, t.henry, t.farad, t.k, t.primary_k, t.stray, t.secondary_c
    ))
}

#[unsafe(no_mangle)]
pub extern "C" fn if_hz() -> f64 {
    IF_HZ
}

fn netlist(t: &IfTransformer) -> Result<String> {
    let circuit = t.circuit()?.expand()?;
    let mut data = format!(r#"{{"ports":{:?},"parts":["#, IF_PORTS);
    for (i, part) in circuit.parts().iter().enumerate() {
        let pins: Vec<_> = part
            .pins
            .iter()
            .map(|v| match v {
                Var::Voltage(s) | Var::Current(s) => s,
            })
            .collect();
        if i > 0 {
            data.push(',');
        }
        write!(data, r#"["{}",{:?},"#, part.id, pins).unwrap();
        if let Some(w) = part.feature::<Winding>() {
            write!(data, r#""Inductor",{},{}]"#, w.coil.0, w.ohms).unwrap();
        } else if let Some(m) = part.feature::<MutualInductance>() {
            write!(data, r#""MutualInductance",{}]"#, m.0).unwrap();
        } else if let Some(c) = part.feature::<ParasiticCapacitor>() {
            write!(
                data,
                r#""ParasiticCapacitor",{},"{}"]"#,
                c.capacitor.0, c.origin
            )
            .unwrap();
        } else if let Some(c) = part.feature::<Capacitor>() {
            write!(data, r#""Capacitor",{}]"#, c.0).unwrap();
        } else {
            return Err("unsupported transformer element".into());
        }
    }
    data.push_str("]}");
    Ok(data)
}

#[unsafe(no_mangle)]
pub extern "C" fn if_circuit(
    a: u32,
    b: u32,
    c: u32,
    q: f64,
    henry: f64,
    farad: f64,
    k: f64,
    primary_k: f64,
    stray: f64,
    secondary_c: f64,
) -> *const u8 {
    // The parent may trim the turns and inductance independently of the catalogue.
    let t = IfTransformer {
        part: "",
        q0: q,
        turns: [a, b, c],
        q,
        henry,
        farad,
        k,
        primary_k,
        stray,
        secondary_c,
    };
    netlist(&t).map(publish).unwrap_or(std::ptr::null())
}
