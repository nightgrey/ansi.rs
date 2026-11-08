use crate::{Viewport, ViewportDiff};
use derive_more::Deref;
use std::time::Duration;

#[derive(Clone, Deref)]
pub struct FrameCtx {
    #[deref]
    pub viewport: Viewport,
    pub diff: ViewportDiff,
    pub id: u64,
    pub delta: Duration,
}
