//! Looks for the ways to this computer without a call: a connection to nobody, which is closed again.

use super::connection::{configuration, failed};
use libwebrtc::{
    data_channel::DataChannelInit,
    peer_connection::{IceGatheringState, OfferOptions, PeerConnection},
    peer_connection_factory::{ContinualGatheringPolicy, PeerConnectionFactory},
};
use ows_calls::{contract::IceServer, engine::Failure};
use std::{
    sync::mpsc::channel,
    time::{Duration, Instant},
};

struct Open(PeerConnection);
impl Drop for Open {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// Answers once there are no more, or after so long, with those there are by then. It waits here.
pub fn gather(
    factory: &PeerConnectionFactory,
    servers: &[IceServer],
    relay_only: bool,
    long: Duration,
) -> Result<Vec<String>, Failure> {
    let until = Instant::now() + long;
    let mut settings = configuration(servers, relay_only);
    // A call goes on looking, and would never say that these are all.
    settings.continual_gathering_policy = ContinualGatheringPolicy::GatherOnce;
    let peer = Open(factory.create_peer_connection(settings).map_err(failed)?);
    let (tell, told) = channel();
    let over = tell.clone();
    peer.0.on_ice_candidate(Some(Box::new(move |found| {
        let _ = tell.send(Some(found.candidate()));
    })));
    peer.0
        .on_ice_gathering_state_change(Some(Box::new(move |state| {
            if state == IceGatheringState::Complete {
                let _ = over.send(None);
            }
        })));
    // Something has to be asked for: a channel, which needs no device.
    let _channel = peer
        .0
        .create_data_channel("open-workspace-network-check", DataChannelInit::default())
        .map_err(failed)?;
    super::wait(async {
        let offer = peer.0.create_offer(OfferOptions::default()).await?;
        peer.0.set_local_description(offer).await
    })
    .map_err(failed)?;
    let next = || {
        let left = until.saturating_duration_since(Instant::now());
        told.recv_timeout(left).ok().flatten()
    };
    Ok(std::iter::from_fn(next).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Library;

    /// It asks no server, and nothing is captured.
    #[test]
    fn a_computer_finds_its_own_addresses() {
        let library = Library::new(false);
        let began = Instant::now();
        let long = Duration::from_millis(1800);
        let found = gather(&library.factory, &[], false, long).unwrap();
        assert!(began.elapsed() < long + Duration::from_millis(500));
        assert!(
            found.iter().all(|line| line.contains(" typ host")),
            "{found:?}"
        );
        let nowhere = gather(&library.factory, &[], true, Duration::from_millis(300)).unwrap();
        assert!(nowhere.is_empty(), "there is no relay: {nowhere:?}");
    }
}
