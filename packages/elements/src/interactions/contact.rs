use crate::{Pin, Resistor, Socket};
use circuit_core::{Generated, Instance, Interaction, Point, Result};
use std::{collections::BTreeSet, rc::Rc};

pub struct Contact;

impl Contact {
    /// Used by both explicit contacts and unbranched pins whose resistance
    /// can be folded into their lead without introducing a redundant node.
    pub fn fit(delta: Point, pin: &Pin, hole: &Socket) -> Result<Option<f64>> {
        let len = hole.axis.length();
        if ![
            len,
            hole.radius,
            hole.first,
            hole.full,
            hole.stop,
            hole.ohms,
        ]
        .iter()
        .all(|v| v.is_finite() && *v >= 0.)
            || len == 0.
            || hole.radius == 0.
            || hole.first >= hole.full
            || hole.full > hole.stop
        {
            return Err("invalid socket".into());
        }
        let axis = hole.axis * (1. / len);
        let depth = (delta.dot(axis) * 1e9).round() / 1e9;
        if (delta - axis * depth).length() > hole.radius || depth > hole.stop || depth <= hole.first
        {
            return Ok(None);
        }
        let fraction = ((depth - hole.first) / (hole.full - hole.first)).min(1.);
        let ohms = (pin.ohms + hole.ohms) / fraction + pin.film;
        if ohms < 0. || !ohms.is_finite() {
            return Err("invalid contact resistance".into());
        }
        Ok(Some(ohms))
    }
}

impl Interaction for Contact {
    fn name(&self) -> &'static str {
        "contact"
    }
    fn priority(&self) -> i32 {
        -10
    }
    fn expand(&self, parts: &[Instance]) -> Result<Vec<Generated>> {
        let sockets: Vec<_> = parts
            .iter()
            .filter_map(|p| p.feature::<Socket>().map(|s| (p, s)))
            .collect();
        let mut used = BTreeSet::new();
        let mut out = Vec::new();
        for part in parts {
            let Some(pin) = part.feature::<Pin>() else {
                continue;
            };
            if ![pin.ohms, pin.film]
                .iter()
                .all(|x| x.is_finite() && *x >= 0.)
            {
                return Err("invalid pin".into());
            }
            let mut matched = false;
            for &(base, hole) in &sockets {
                let Some(r) = Self::fit(part.at - base.at, pin, hole)? else {
                    continue;
                };
                if r == 0. {
                    return Err("zero resistance requires a shared net".into());
                }
                if matched || !used.insert(&base.id) {
                    return Err(format!("ambiguous contact at {}", base.id));
                }
                matched = true;
                let a = part.pins.first().ok_or("missing pin node")?;
                let b = base.pins.first().ok_or("missing socket node")?;
                if a == b {
                    return Err("contact bypassed by ideal connection".into());
                }
                out.push(Generated {
                    key: part.id.clone(),
                    model: Rc::new(Resistor(r)),
                    pins: vec![a.clone(), b.clone()],
                    participants: vec![part.id.clone(), base.id.clone()],
                });
            }
        }
        Ok(out)
    }
}
