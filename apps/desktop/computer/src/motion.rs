//! Whether the person asked the system for less motion. Browsers ask the same of each system for the page.
//! Where the system does not answer, nobody knows.

/// It may wait for another program and belongs on a thread that nothing waits for.
#[cfg(target_os = "macos")]
pub fn is_less() -> Option<bool> {
    let system = objc2_app_kit::NSWorkspace::sharedWorkspace();
    Some(system.accessibilityDisplayShouldReduceMotion())
}

/// It may wait for another program and belongs on a thread that nothing waits for.
#[cfg(windows)]
pub fn is_less() -> Option<bool> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut moves = 1i32;
    // SAFETY: The system writes one whole number, whether controls and windows move, where it is told to.
    let said =
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut moves).cast(), 0) };
    (said != 0).then_some(moves == 0)
}

#[cfg(target_os = "linux")]
pub use linux::is_less;

/// The desktops say it through the portal: GNOME's own setting, which others keep as well, and the one that the portal
/// has for all of them.
#[cfg(target_os = "linux")]
mod linux {
    use std::{collections::HashMap, time::Duration};
    use zbus::{Connection, OwnedVariant, Proxy, block_on, connection::Builder};

    const PORTAL: &str = "org.freedesktop.portal.Desktop";
    const PLACE: &str = "/org/freedesktop/portal/desktop";
    const SETTINGS: &str = "org.freedesktop.portal.Settings";
    const GNOME: &str = "org.gnome.desktop.interface";
    const ALL: &str = "org.freedesktop.appearance";
    /// A desktop may take some seconds to start its portal. One that hangs must not keep the thread for good.
    const PATIENCE: Duration = Duration::from_secs(5);

    /// It may wait for another program and belongs on a thread that nothing waits for.
    pub fn is_less() -> Option<bool> {
        let ask = async || {
            let bus = Builder::session().method_timeout(PATIENCE).build().await?;
            ask(&bus).await
        };
        block_on(ask()).ok()
    }

    async fn ask(bus: &Connection) -> zbus::Result<bool> {
        let settings = Proxy::new(bus, PORTAL, PLACE, SETTINGS).await?;
        let said: HashMap<String, HashMap<String, OwnedVariant>> =
            settings.call("ReadAll", &(&[GNOME, ALL][..],)).await?;
        let of = |space: &str, name: &str| said.get(space)?.get(name);
        let moves = of(GNOME, "enable-animations").and_then(|it| bool::try_from(it).ok());
        let less = of(ALL, "reduced-motion").and_then(|it| u32::try_from(it).ok());
        Ok(moves == Some(false) || less == Some(1))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::unix::net::UnixStream;
        use zbus::Guid;

        /// The portal of a desktop with these two settings.
        struct Portal(Option<bool>, Option<u32>);
        #[zbus::interface(name = "org.freedesktop.portal.Settings")]
        impl Portal {
            fn read_all(
                &self,
                spaces: Vec<String>,
            ) -> HashMap<String, HashMap<String, OwnedVariant>> {
                assert_eq!(spaces, [GNOME, ALL]);
                let moves = self.0.map(|it| ("enable-animations".to_owned(), it.into()));
                let less = self.1.map(|it| ("reduced-motion".to_owned(), it.into()));
                HashMap::from([
                    (GNOME.to_owned(), moves.into_iter().collect()),
                    (ALL.to_owned(), less.into_iter().collect()),
                ])
            }
        }
        fn said(portal: Portal) -> bool {
            let (ours, theirs) = UnixStream::pair().unwrap();
            let service = std::thread::spawn(move || {
                let service = Builder::unix_stream(theirs)
                    .server(Guid::generate())
                    .p2p()
                    .serve_at(PLACE, portal);
                block_on(service.build()).unwrap()
            });
            let bus = block_on(Builder::unix_stream(ours).p2p().build()).unwrap();
            let _service = service.join().unwrap();
            block_on(ask(&bus)).unwrap()
        }

        #[test]
        fn the_desktop_says_whether_things_move() {
            assert!(!said(Portal(None, None)));
            assert!(!said(Portal(Some(true), Some(0))));
            assert!(said(Portal(Some(false), None)));
            assert!(said(Portal(Some(true), Some(1))));
        }
    }
}
