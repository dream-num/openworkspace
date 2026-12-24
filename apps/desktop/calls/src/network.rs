//! Whether calls work from where this device is, before anybody is called: what the server offers, and which ways the
//! library finds. The rules and the words are the page's (`modules/meet/client/call/network-check.ts`).

use crate::{
    contract::IceServer,
    engine::{Engine, Failure},
};
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    sync::Arc,
    time::{Duration, Instant},
};

/// How long the ways are looked for. What a slow server answers later is not counted.
const LOOK: Duration = Duration::from_millis(1800);

/// What `rtc.network.check` answers, as far as it is needed.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Offered {
    pub media: Service,
    pub turn: Relay,
    pub ice_servers: Vec<IceServer>,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Service {
    /// `ready`, `not_configured` or `unavailable`.
    pub state: String,
    pub reason: Option<String>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Relay {
    pub configured: bool,
    /// Whether this device got a name and a password for it.
    pub delivered: bool,
    pub has_udp_relay: bool,
    pub has_tcp_relay: bool,
    pub has_tls_relay: bool,
    pub has_tls443_relay: bool,
}
impl Relay {
    fn any(self) -> bool {
        self.has_udp_relay || self.has_tcp_relay || self.has_tls_relay
    }
}

/// The ways that were found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ways {
    /// Whether this build can look for one at all.
    pub supported: bool,
    /// From this computer's own addresses, from those a router gives it, and through a relay.
    pub host: usize,
    pub srflx: usize,
    pub relay: usize,
    pub protocols: BTreeSet<String>,
    pub took: Duration,
    pub error: Option<String>,
}
impl Ways {
    /// Counts one, as the library writes it: `candidate:1 1 udp 2122260223 192.168.1.10 54321 typ host`.
    fn count(&mut self, line: &str) {
        let mut parts = line.split_whitespace();
        if let Some(protocol) = parts.nth(2) {
            self.protocols.insert(protocol.to_lowercase());
        }
        let kind = parts.skip_while(|part| *part != "typ").nth(1);
        match kind.unwrap_or_default().to_lowercase().as_str() {
            "host" => self.host += 1,
            "srflx" => self.srflx += 1,
            "relay" => self.relay += 1,
            _ => {}
        }
    }

    /// Looks for them. Nothing is captured, and nobody is called.
    pub async fn find(engine: &Arc<dyn Engine>, servers: &[IceServer], relay_only: bool) -> Self {
        let began = Instant::now();
        let found = engine.gather(servers, relay_only, LOOK).await;
        let mut ways = Self {
            supported: found != Err(Failure::Unsupported),
            took: began.elapsed(),
            ..Self::default()
        };
        match found {
            Ok(lines) => lines.iter().for_each(|line| ways.count(line)),
            Err(Failure::Unsupported) => {}
            Err(failure) => ways.error = Some(failure.to_string()),
        }
        ways
    }
}

/// The worst of several is the largest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    #[default]
    Ok,
    Degraded,
    Failed,
}
impl How {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Degraded => "degraded",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// `media`, `direct` or `relay`.
    pub id: &'static str,
    pub how: How,
    /// Which sentence says why.
    pub code: &'static str,
    /// What the server or the library adds to it.
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub items: [Item; 3],
    pub ways: Ways,
    /// Whether calls can be told to go through the relay alone.
    pub can_relay: bool,
}

impl Report {
    pub fn of(offered: &Offered, ways: Ways) -> Self {
        let item = |id, how, code, detail| Item {
            id,
            how,
            code,
            detail,
        };
        let reason = offered.media.reason.clone();
        let media = match offered.media.state.as_str() {
            "ready" => item("media", How::Ok, "media_ready", None),
            "not_configured" => item("media", How::Degraded, "media_not_configured", reason),
            _ => item("media", How::Failed, "media_unavailable", reason),
        };
        let direct = if !ways.supported {
            item("direct", How::Failed, "webrtc_unsupported", None)
        } else if ways.srflx > 0 {
            item("direct", How::Ok, "direct_srflx", None)
        } else if ways.host > 0 {
            item("direct", How::Ok, "direct_host", None)
        } else {
            item("direct", How::Degraded, "direct_none", ways.error.clone())
        };
        let turn = offered.turn;
        let (how, code) = if turn.configured && !turn.delivered && turn.any() {
            (How::Failed, "relay_misconfigured")
        } else if !turn.configured || !turn.any() {
            (How::Degraded, "relay_not_configured")
        } else if ways.relay > 0 && turn.has_tls443_relay {
            (How::Ok, "relay_gathered_tls443")
        } else if ways.relay > 0 {
            (How::Ok, "relay_gathered")
        } else if turn.has_tls443_relay {
            (How::Ok, "relay_tls443_configured")
        } else if turn.has_tcp_relay || turn.has_tls_relay {
            (How::Degraded, "relay_tcp_configured")
        } else {
            (How::Degraded, "relay_udp_only")
        };
        Self {
            items: [media, direct, item("relay", how, code, None)],
            ways,
            can_relay: turn.delivered && turn.any(),
        }
    }

    /// How it is as a whole: as the worst of it.
    pub fn how(&self) -> How {
        self.items
            .iter()
            .map(|item| item.how)
            .max()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counted(lines: &[&str]) -> Ways {
        let mut ways = Ways {
            supported: true,
            ..Ways::default()
        };
        lines.iter().for_each(|line| ways.count(line));
        ways
    }
    const HOST: &str = "candidate:1 1 udp 2122260223 192.168.1.10 54321 typ host";
    const SRFLX: &str =
        "candidate:2 1 UDP 1686052607 203.0.113.5 54322 typ srflx raddr 192.168.1.10 rport 54321";
    const RELAY: &str =
        "candidate:3 1 tcp 41885439 203.0.113.20 49152 typ relay raddr 203.0.113.5 rport 443";

    fn ready() -> Offered {
        Offered {
            media: Service {
                state: "ready".into(),
                reason: None,
            },
            turn: Relay {
                configured: true,
                delivered: true,
                has_udp_relay: true,
                has_tcp_relay: true,
                has_tls_relay: true,
                has_tls443_relay: true,
            },
            ice_servers: vec![],
        }
    }
    fn codes(report: &Report) -> [&str; 3] {
        report.items.each_ref().map(|item| item.code)
    }

    #[test]
    fn ways_are_counted_as_the_library_writes_them() {
        let ways = counted(&[
            HOST,
            SRFLX,
            RELAY,
            "candidate:4 1 tcp 1 10.0.0.1 9 typ prflx",
            "",
        ]);
        assert_eq!((ways.host, ways.srflx, ways.relay), (1, 1, 1));
        assert_eq!(
            ways.protocols.into_iter().collect::<Vec<_>>(),
            ["tcp", "udp"]
        );
    }

    /// The cases of `network-check.test.ts`.
    #[test]
    fn a_report_says_what_a_company_network_needs() {
        let report = Report::of(&ready(), counted(&[HOST, SRFLX, RELAY]));
        assert_eq!((report.how(), report.can_relay), (How::Ok, true));
        assert_eq!(
            codes(&report),
            ["media_ready", "direct_srflx", "relay_gathered_tls443"]
        );

        let nothing = Offered {
            media: Service {
                state: "not_configured".into(),
                reason: Some("No media".into()),
            },
            ..Offered::default()
        };
        let report = Report::of(&nothing, counted(&[HOST]));
        assert_eq!((report.how(), report.can_relay), (How::Degraded, false));
        assert_eq!(
            codes(&report),
            [
                "media_not_configured",
                "direct_host",
                "relay_not_configured"
            ]
        );
        assert_eq!(report.items[0].detail.as_deref(), Some("No media"));

        let mut secret = ready();
        secret.turn.delivered = false;
        let report = Report::of(&secret, Ways::default());
        assert_eq!((report.how(), report.can_relay), (How::Failed, false));
        assert_eq!(
            codes(&report),
            ["media_ready", "webrtc_unsupported", "relay_misconfigured"]
        );
        assert_eq!(report.items[1].detail, None);
    }

    #[test]
    fn a_relay_is_told_by_what_gets_through_a_firewall() {
        let with = |change: fn(&mut Relay), lines: &[&str]| {
            let mut offered = ready();
            change(&mut offered.turn);
            let report = Report::of(&offered, counted(lines));
            (report.items[2].how, report.items[2].code)
        };
        let udp = |turn: &mut Relay| {
            (
                turn.has_tcp_relay,
                turn.has_tls_relay,
                turn.has_tls443_relay,
            ) = (false, false, false);
        };
        assert_eq!(with(|_| {}, &[]), (How::Ok, "relay_tls443_configured"));
        assert_eq!(with(udp, &[RELAY]), (How::Ok, "relay_gathered"));
        assert_eq!(with(udp, &[HOST]), (How::Degraded, "relay_udp_only"));
        let other_port = |turn: &mut Relay| turn.has_tls443_relay = false;
        assert_eq!(
            with(other_port, &[]),
            (How::Degraded, "relay_tcp_configured")
        );
    }

    #[test]
    fn a_library_that_found_nothing_says_why() {
        let ways = Ways {
            supported: true,
            error: Some("no sockets".into()),
            ..Ways::default()
        };
        let direct = &Report::of(&ready(), ways).items[1];
        assert_eq!((direct.how, direct.code), (How::Degraded, "direct_none"));
        assert_eq!(direct.detail.as_deref(), Some("no sockets"));
    }
}
