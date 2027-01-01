use crate::host::Host;
use crate::outbox::Outbox;
use crate::wire::Wire;
use std::time::Duration;

pub const RETRY_FIRST: Duration = Duration::from_secs(1);
pub const RETRY_MOST: Duration = Duration::from_secs(60);
pub const TURN_EVERY: Duration = Duration::from_secs(60);

pub fn longer(retry: Duration) -> Duration {
    (retry * 2).min(RETRY_MOST)
}

#[cfg(feature = "net")]
pub fn round(h: &dyn Host, ob: Option<&dyn Outbox>) -> Result<crate::post::Pulled, crate::host::Said> {
    crate::post::pull_all(h, ob)
}

#[cfg(feature = "net")]
pub fn facts_changed(h: &dyn Host, ob: Option<&dyn Outbox>, fan: &dyn crate::host::Fan) -> usize {
    crate::wire::now(facts_changed_over(&crate::net::Desk(fan), h, ob))
}

pub async fn facts_changed_over<W: Wire>(w: &W, h: &dyn Host, ob: Option<&dyn Outbox>) -> usize {
    let kept = crate::post::rejudge_over(w, h).await;
    let Some(set) = h.set().filter(|s| s.on) else { return kept };
    let mut kept = kept;
    for (owner, seat) in h.locals() {
        if crate::halt::on() {
            break;
        }
        kept += crate::post::bring_back_all(w, h, &owner, &seat, &set).await;
        crate::post::resume_over(w, h, &owner).await;
        if let Some(ob) = ob {
            crate::outbox::tick_all_over(w, h, ob, &owner, &set).await;
        }
    }
    kept
}
