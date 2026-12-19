use crate::{Circuit, Origin, Point, Result, Stamp, Var};
use std::{any::Any, rc::Rc};

/// A node names a local net. A branch references a sibling instance's current.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PortKind {
    Node,
    Branch,
}

/// Shared, immutable model. Only solver sessions hold numerical history.
pub trait Element: 'static {
    fn ports(&self) -> usize;
    fn port_kind(&self, _index: usize) -> PortKind {
        PortKind::Node
    }
    fn validate(&self, _here: &Instance, _circuit: &crate::Expanded) -> Result<()> {
        Ok(())
    }
    fn stamp(&self, id: &str, pins: &[Var], out: &mut dyn Stamp) -> Result<()>;
    fn features(&self) -> Vec<&dyn Any> {
        Vec::new()
    }
    fn child(&self) -> Option<(&Circuit, &[String])> {
        None
    }
}

/// A fully resolved primitive, including any component generated during expansion.
pub struct Instance {
    pub id: String,
    pub model: Rc<dyn Element>,
    pub pins: Vec<Var>,
    pub at: Point,
    pub origin: Option<Origin>,
}
impl Instance {
    pub fn feature<T: 'static>(&self) -> Option<&T> {
        self.model
            .features()
            .into_iter()
            .find_map(|f| f.downcast_ref())
    }
}
