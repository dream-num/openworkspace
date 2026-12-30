//! What stands behind the person and what they change of their preview, in the lobby and in a call, and the check of the
//! network.

use super::*;
use ows_backdrop::Eye;
use ows_calls::network::{Offered, Relay, Service};
use ows_meet::call::network::Pretended;
use std::path::PathBuf;

/// A picture of the repository, as somebody's own.
fn own() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    root.join("modules/meet/client/backgrounds/meet-desk.webp")
}

/// The network, once it was slowed down by this much for each picture.
fn slow() -> Result<Eye, String> {
    let mut eye = ows_backdrop::eye()?;
    Ok(Box::new(move |sample| {
        std::thread::sleep(Duration::from_millis(45));
        eye(sample)
    }))
}

impl Walk {
    fn moment(&mut self) {
        self.tour.pass(Duration::from_millis(600));
    }
    /// Scrolls the panel until this stands well within it.
    fn reach(&mut self, name: &str) {
        for turn in 0..60 {
            let on = self.tour.sees(name).then(|| self.tour.wait(name).center());
            if on.is_some_and(|at| (px(240.)..px(840.)).contains(&at.y)) {
                return;
            }
            let down = if turn < 30 { 120. } else { -120. };
            self.tour.scroll("effects panel", down);
            self.tour.pass(Duration::from_millis(60));
        }
        panic!("{name} is not in the panel");
    }
}

#[test]
#[ignore = "takes pictures of a made-up lobby"]
fn of_backgrounds() {
    in_each_look("effects", StandIn::default, backgrounds);
}

fn backgrounds(mut walk: Walk) {
    // Whoever has no camera on can choose as well.
    walk.tour.click("effects");
    walk.tour.wait("effects panel");
    walk.shot("camera-off");
    walk.tour.click("close-panel");
    walk.tour.wait_gone("effects panel");
    walk.tour.click("camera");
    walk.tour.wait("seen myself");
    walk.shot("off");
    walk.tour.click("quick-blur off");
    walk.tour.wait("quick-blur on");
    walk.moment();
    walk.shot("blur");
    walk.tour.click("lobby-more");
    walk.shot("more");
    walk.tour.keys("escape");
    walk.tour.click("effects");
    walk.tour.wait("effects panel");
    walk.shot("panel");
    for mode in [
        "soft", "lounge", "atrium", "mist", "sky", "sunrise", "forest", "violet",
    ] {
        walk.reach(&format!("effect {mode}"));
        walk.tour.click(&format!("effect {mode}"));
        walk.moment();
        walk.shot(mode);
    }
    // By the keys alone: from the choice in use to the next one.
    walk.tour.keys("shift-tab enter");
    walk.moment();
    walk.shot("by-keys");

    walk.reach("own-background");
    let words = std::env::temp_dir().join("ows-no-picture.png");
    std::fs::write(&words, "no picture").unwrap();
    walk.tour.answer([words.clone()]);
    walk.tour.click("own-background");
    walk.tour.wait("problem");
    walk.shot("invalid");
    std::fs::remove_file(words).unwrap();
    walk.tour.answer([own()]);
    walk.tour.click("own-background");
    walk.tour.wait("effect custom");
    walk.moment();
    walk.shot("own");

    walk.tour.click("tab appearance");
    walk.tour.wait("lighting");
    walk.shot("appearance");
    walk.tour.keys("escape");
    walk.tour.wait_gone("effects panel");
    walk.tour.resize(760., 860.);
    walk.moment();
    walk.shot("narrow-lobby");
    walk.tour.click("effects");
    walk.tour.wait("effects preview");
    walk.shot("narrow-panel");
    walk.tour.click("close-panel");
    walk.tour.resize(1440., 900.);

    // In the call the same choice goes on.
    let sent = [
        ("p0", CAMERA, BLUE),
        ("p1", CAMERA, GREEN),
        ("p1", MICROPHONE, None),
    ];
    walk.stand(Stand::In, 2, 0, &sent);
    walk.moment();
    walk.shot("call");
    walk.tour.click("choose-camera");
    walk.shot("call-menu");
    walk.tour.click("all effects");
    walk.tour.wait("effects preview");
    walk.shot("call-panel");
    walk.tour.click("effect off");
    walk.moment();
    walk.shot("call-off");
    walk.stand(Stand::In, 2, 0, &[("p1", CAMERA, GREEN)]);
    walk.moment();
    walk.shot("call-camera-off");
    walk.tour.keys("escape");
    walk.tour.wait_gone("effects preview");
    walk.tour.update(|_, cx| ows_meet::call::put_away(cx));
}

#[test]
#[ignore = "takes pictures of a made-up lobby"]
fn of_a_slow_computer() {
    let engine = || {
        let engine = StandIn::default();
        *engine.eye.lock().unwrap() = Some(Arc::new(slow));
        engine
    };
    in_each_look("effects", engine, |mut walk| {
        walk.tour.click("camera");
        walk.tour.wait("seen myself");
        walk.tour.click("quick-blur off");
        walk.tour.wait("effects reduced");
        walk.shot("reduced");
        walk.stand(
            Stand::In,
            2,
            0,
            &[("p0", CAMERA, BLUE), ("p1", CAMERA, GREEN)],
        );
        walk.tour.wait("effects reduced");
        walk.shot("call-reduced");
        walk.tour.update(|_, cx| ows_meet::call::put_away(cx));
    });
}

#[test]
#[ignore = "takes pictures of a made-up lobby"]
fn of_what_does_not_work() {
    let engine = || {
        let engine = StandIn::default();
        *engine.eye.lock().unwrap() = Some(Arc::new(|| {
            std::thread::sleep(Duration::from_secs(4));
            Err("a made-up reason".into())
        }));
        engine
    };
    in_each_look("effects", engine, |mut walk| {
        walk.tour.click("camera");
        walk.tour.wait("seen myself");
        walk.tour.click("quick-blur off");
        walk.tour.wait("effects wait");
        walk.shot("preparing");
        walk.tour.wait("effects failed");
        walk.shot("failed");
        walk.tour.click("effects");
        walk.tour.wait("effects panel");
        walk.tour.wait("effects failed");
        walk.shot("failed-panel");
        walk.tour.click("close-panel");
        walk.stand(
            Stand::In,
            2,
            0,
            &[("p0", CAMERA, BLUE), ("p1", CAMERA, GREEN)],
        );
        walk.tour.wait("effects failed");
        walk.shot("call-failed");
        walk.tour.click("effects-again");
        walk.tour.wait("effects failed");
        walk.tour.update(|_, cx| ows_meet::call::put_away(cx));
    });
}

#[test]
#[ignore = "takes pictures of a made-up network"]
fn of_the_network() {
    let engine = || {
        let engine = StandIn::default();
        let line = |kind: &str| format!("candidate:1 1 udp 1 192.0.2.10 54321 typ {kind}");
        let ways = ["host", "host", "srflx", "relay"].map(line);
        *engine.ways.lock().unwrap() = Some(Ok(ways.into()));
        engine
    };
    in_each_look("network", engine, network);
}

fn offered(state: &str, configured: bool, delivered: bool) -> Offered {
    Offered {
        media: Service {
            state: state.into(),
            reason: None,
        },
        turn: Relay {
            configured,
            delivered,
            has_udp_relay: configured,
            has_tcp_relay: configured,
            has_tls_relay: configured,
            has_tls443_relay: configured,
        },
        ice_servers: vec![],
    }
}

fn network(mut walk: Walk) {
    let check = |walk: &mut Walk, offered: Option<Offered>, how: &str, name: &str| {
        if let Some(offered) = offered {
            walk.tour.update(|_, cx| cx.set_global(Pretended(offered)));
        }
        walk.tour.click("lobby-more");
        walk.tour.click("lobby network");
        walk.tour.wait(&format!("network {how}"));
        walk.shot(name);
        walk.tour.click("confirm");
        walk.tour.wait_gone(&format!("network {how}"));
    };
    // What this workspace offers, which has no service for the sound and the pictures.
    check(&mut walk, None, "degraded", "real");
    check(&mut walk, Some(offered("ready", true, true)), "ok", "ok");
    check(
        &mut walk,
        Some(offered("unavailable", true, false)),
        "failed",
        "failed",
    );
    check(
        &mut walk,
        Some(offered("ready", false, false)),
        "degraded",
        "no-relay",
    );

    walk.tour
        .update(|_, cx| cx.set_global(Pretended(offered("ready", true, true))));
    walk.tour.click("lobby-more");
    walk.tour.click("lobby network");
    walk.tour.wait("network ok");
    walk.tour.click("relay-only");
    walk.moment();
    walk.shot("relay-only");
    walk.tour.click("check-again");
    walk.moment();
    walk.tour.wait("network ok");
    // It is there no more, so the calls go the other ways again.
    walk.tour
        .update(|_, cx| cx.set_global(Pretended(offered("ready", false, false))));
    walk.tour.click("check-again");
    walk.tour.wait("network degraded");
    walk.shot("relay-gone");
    walk.tour.click("confirm");

    walk.tour
        .update(|window, cx| ows_ui::open(Route::of(["meet"]), window, cx));
    walk.tour.click("place settings");
    walk.tour.bring("check-network");
    walk.shot("settings");
    walk.tour.click("check-network");
    walk.tour.wait("network degraded");
    walk.shot("settings-check");
    walk.tour.click("confirm");
    walk.tour.update(|_, cx| ows_meet::call::put_away(cx));
}
