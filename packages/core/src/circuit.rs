use crate::{Element, Instance, Interaction, Origin, Point, PortKind, Result, Stamp, Var};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

struct Part {
    id: String,
    model: Rc<dyn Element>,
    nets: Vec<String>,
    at: Point,
}

/// Pins on a common local net are ideally connected. Physical contacts use distinct nets.
#[derive(Default)]
pub struct Circuit {
    parts: Vec<Part>,
    rules: Vec<Box<dyn Interaction>>,
}

fn valid(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('@') && !name.contains('/') && name.trim() == name
}

impl Circuit {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add<const N: usize>(
        &mut self,
        id: &str,
        model: impl Element,
        nets: [&str; N],
    ) -> Result<()> {
        self.place(id, model, nets, Point::ZERO)
    }

    pub fn place<const N: usize>(
        &mut self,
        id: &str,
        model: impl Element,
        nets: [&str; N],
        at: Point,
    ) -> Result<()> {
        return self.mount(id, Rc::new(model), &nets, at);
    }
    pub fn mount(
        &mut self,
        id: &str,
        model: Rc<dyn Element>,
        nets: &[&str],
        at: Point,
    ) -> Result<()> {
        if !valid(id) || self.parts.iter().any(|p| p.id == id) {
            return Err(format!("duplicate or invalid instance {id}"));
        }
        if nets.len() != model.ports() || nets.iter().any(|n| !valid(n)) || !at.finite() {
            return Err(format!("invalid ports or placement on {id}"));
        }
        self.parts.push(Part {
            id: id.into(),
            model,
            nets: nets.iter().map(|s| String::from(*s)).collect(),
            at,
        });
        Ok(())
    }

    pub fn register(&mut self, rule: impl Interaction) -> Result<()> {
        if !valid(rule.name()) || self.rules.iter().any(|r| r.name() == rule.name()) {
            return Err(format!("duplicate or invalid rule {}", rule.name()));
        }
        self.rules.push(Box::new(rule));
        self.rules.sort_by_key(|r| r.priority());
        Ok(())
    }

    /// Boundary order is the pin order of this reusable component.
    /// Even a local "0" stays private unless explicitly exposed.
    pub fn into_element<const N: usize>(self, ports: [&str; N]) -> Result<Assembly> {
        let mut seen = BTreeSet::new();
        for name in ports {
            if !seen.insert(name)
                || !self.parts.iter().any(|p| {
                    p.nets
                        .iter()
                        .enumerate()
                        .any(|(i, s)| s == name && p.model.port_kind(i) == PortKind::Node)
                })
            {
                return Err(format!("unknown or repeated port {name}"));
            }
        }
        Ok(Assembly {
            inner: Rc::new(self),
            ports: ports.map(String::from).into(),
        })
    }

    pub fn expand(&self) -> Result<Expanded> {
        let mut parts = Vec::new();
        self.flatten("", Point::ZERO, &BTreeMap::new(), &mut parts)?;
        let expanded = Expanded { parts };
        for instance in expanded.parts() {
            instance.model.validate(instance, &expanded)?;
        }
        Ok(expanded)
    }

    fn flatten(
        &self,
        prefix: &str,
        base: Point,
        aliases: &BTreeMap<&str, Var>,
        out: &mut Vec<Instance>,
    ) -> Result<()> {
        let start = out.len();
        for part in &self.parts {
            let at = base + part.at;
            let id = format!("{prefix}{}", part.id);
            let pins: Vec<_> = part
                .nets
                .iter()
                .enumerate()
                .map(|(index, net)| {
                    if part.model.port_kind(index) == PortKind::Branch {
                        return Var::Current(format!("{prefix}{net}"));
                    }
                    aliases
                        .get(net.as_str())
                        .cloned()
                        .unwrap_or_else(|| Var::Voltage(format!("{prefix}{net}")))
                })
                .collect();
            if let Some((child, ports)) = part.model.child() {
                if ports.len() != pins.len() {
                    return Err(format!("invalid boundary {id}"));
                }
                let bindings = ports.iter().map(String::as_str).zip(pins).collect();
                child.flatten(&format!("{id}/"), at, &bindings, out)?;
            } else {
                out.push(Instance {
                    id,
                    model: part.model.clone(),
                    pins,
                    at,
                    origin: None,
                });
            }
        }
        for rule in &self.rules {
            let items = rule.expand(&out[start..])?;
            for item in items {
                let id = format!("{prefix}@{}/{}", rule.name(), item.key);
                if item.key.is_empty()
                    || item.model.ports() != item.pins.len()
                    || item.model.child().is_some()
                    || out.iter().any(|p| p.id == id)
                    || item
                        .participants
                        .iter()
                        .any(|src| !out[start..].iter().any(|p| p.id == *src))
                    || item.pins.iter().any(|pin| {
                        !out[start..].iter().any(|p| {
                            p.pins.contains(pin) || matches!(pin,Var::Current(name) if name==&p.id)
                        })
                    })
                {
                    return Err(format!("invalid or duplicate expansion {id}"));
                }
                out.push(Instance {
                    id,
                    model: item.model,
                    pins: item.pins,
                    at: base,
                    origin: Some(Origin {
                        rule: rule.name(),
                        participants: item.participants,
                    }),
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct Assembly {
    inner: Rc<Circuit>,
    ports: Vec<String>,
}
impl Element for Assembly {
    fn ports(&self) -> usize {
        self.ports.len()
    }
    fn child(&self) -> Option<(&Circuit, &[String])> {
        Some((&self.inner, &self.ports))
    }
    fn stamp(&self, _: &str, _: &[Var], _: &mut dyn Stamp) -> Result<()> {
        Err("assembly must be flattened before stamping".into())
    }
}

pub struct Expanded {
    parts: Vec<Instance>,
}
impl Expanded {
    pub fn parts(&self) -> &[Instance] {
        &self.parts
    }
    pub fn get(&self, id: &str) -> Option<&Instance> {
        self.parts.iter().find(|p| p.id == id)
    }
}
