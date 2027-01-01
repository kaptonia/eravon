pub trait Transport: Clone + Send + Sync + 'static {}

#[derive(Clone, Copy, Debug, Default)]
pub struct Auto;

impl Transport for Auto {}
