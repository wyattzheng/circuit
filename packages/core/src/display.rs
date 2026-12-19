use crate::{Element, Result};

/// A pixel surface advertised by a component, independent of any mesh or GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surface {
    pub width: usize,
    pub height: usize,
}

pub struct Pixels<'a> {
    pub surface: Surface,
    pub rgba: &'a [u8],
}
pub trait DisplayState {
    fn pixels(&self) -> Pixels<'_>;
}

/// A discrete-time component with explicit per-instance state.
/// Inputs are already latched by its driver. Feedback is read from the accepted state.
pub trait ClockedElement: Element {
    type State;
    type Input<'a>;
    fn advance(&self, state: &mut Self::State, input: Self::Input<'_>) -> Result<()>;
}
