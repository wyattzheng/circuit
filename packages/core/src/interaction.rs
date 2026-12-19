use crate::{Element, Instance, Result, Var};
use std::rc::Rc;

/// Rules operate on resolved instances, never on matrices or on the submitted circuit.
pub trait Interaction: 'static {
    fn name(&self) -> &'static str;
    fn priority(&self) -> i32 {
        0
    }
    fn expand(&self, parts: &[Instance]) -> Result<Vec<Generated>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    pub rule: &'static str,
    pub participants: Vec<String>,
}

pub struct Generated {
    pub key: String,
    pub model: Rc<dyn Element>,
    pub pins: Vec<Var>,
    pub participants: Vec<String>,
}
