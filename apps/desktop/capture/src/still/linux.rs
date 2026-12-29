//! The screens of Linux. X11 shows every program all of it, in one picture for all displays together. Wayland shows it
//! to none: there the desktop's own window lets the person choose, and hands over what was chosen.

use ashpd::{Error, desktop::ResponseError, desktop::screenshot::Screenshot, zbus};
use gpui::Window;
use ows_ui::capture::{Over, Permission, Picture, Standing, Still, Stills, Trouble};
use x11rb::{
    connection::Connection,
    protocol::xproto::{Atom, AtomEnum, ConnectionExt, ImageFormat, ImageOrder, MapState},
    rust_connection::RustConnection,
};

/// A window manager alone can put a window away. The client's own goes before instead.
pub const LEAVES_US_OUT: bool = false;

pub fn all(_: bool) -> Result<Stills, Trouble> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return zbus::block_on(chosen()).map(Stills::Chosen);
    }
    let failed = |why: Box<dyn std::error::Error>| Trouble::Other(why.to_string());
    whole()
        .map(|still| Stills::Displays(vec![still]))
        .map_err(failed)
}

async fn chosen() -> Result<Picture, Trouble> {
    let failed = |error: Error| match error {
        Error::Response(ResponseError::Cancelled) => Trouble::Dismissed,
        Error::PortalNotFound(_) => Trouble::Unsupported,
        error => Trouble::Other(error.to_string()),
    };
    let request = Screenshot::request()
        .interactive(true)
        .modal(true)
        .send()
        .await;
    let answer = request
        .and_then(|request| request.response())
        .map_err(failed)?;
    let path = answer
        .uri()
        .as_str()
        .strip_prefix("file://")
        .ok_or(Trouble::Unsupported)?;
    let bytes = std::fs::read(plain(path)).map_err(|error| Trouble::Other(error.to_string()))?;
    Picture::read(&bytes).ok_or(Trouble::Unsupported)
}
/// A path as it is, out of an address, where `%20` stands for a space.
fn plain(path: &str) -> std::path::PathBuf {
    use std::os::unix::ffi::OsStringExt;
    let (mut all, mut left) = (vec![], path.bytes());
    while let Some(byte) = left.next() {
        let mut digit = || left.next().and_then(|digit| char::from(digit).to_digit(16));
        all.push(match byte {
            b'%' => (digit().unwrap_or(0) * 16 + digit().unwrap_or(0)) as u8,
            byte => byte,
        });
    }
    std::ffi::OsString::from_vec(all).into()
}

fn whole() -> Result<Still, Box<dyn std::error::Error>> {
    let (server, screen) = RustConnection::connect(None)?;
    let root = server.setup().roots[screen].root;
    let about = server.get_geometry(root)?.reply()?;
    let (width, height) = (about.width, about.height);
    let picture = server
        .get_image(ImageFormat::Z_PIXMAP, root, 0, 0, width, height, !0)?
        .reply()?;
    let count = usize::from(width) * usize::from(height) * 4;
    if picture.data.len() != count || !matches!(picture.depth, 24 | 32) {
        return Err(format!("a screen with {} bits for a point", picture.depth).into());
    }
    let mut points = picture.data;
    let first_is_blue = server.setup().image_byte_order == ImageOrder::LSB_FIRST;
    for point in points.as_chunks_mut::<4>().0 {
        if !first_is_blue {
            point.reverse();
        }
        point[3] = 255;
    }
    Ok(Still {
        display: screen as u64,
        windows: windows(&server, root).unwrap_or_default(),
        picture: Picture::new(width.into(), height.into(), points),
    })
}

/// The windows by the window manager's own list, the one in front first, each with its frame.
fn windows(
    server: &RustConnection,
    root: u32,
) -> Result<Vec<Standing>, Box<dyn std::error::Error>> {
    let atom = |name: &str| -> Result<Atom, Box<dyn std::error::Error>> {
        Ok(server.intern_atom(false, name.as_bytes())?.reply()?.atom)
    };
    let (list, frame, name) = (
        atom("_NET_CLIENT_LIST_STACKING")?,
        atom("_NET_FRAME_EXTENTS")?,
        atom("_NET_WM_NAME")?,
    );
    let numbers =
        |of: u32, what: Atom, kind: AtomEnum| -> Result<Vec<u32>, Box<dyn std::error::Error>> {
            let all = server
                .get_property(false, of, what, kind, 0, 1024)?
                .reply()?;
            Ok(all.value32().map(Iterator::collect).unwrap_or_default())
        };
    let mut all = vec![];
    for window in numbers(root, list, AtomEnum::WINDOW)?.into_iter().rev() {
        if server.get_window_attributes(window)?.reply()?.map_state != MapState::VIEWABLE {
            continue;
        }
        let size = server.get_geometry(window)?.reply()?;
        let at = server.translate_coordinates(window, root, 0, 0)?.reply()?;
        let named = server
            .get_property(false, window, name, AtomEnum::ANY, 0, 256)?
            .reply()?;
        let around = numbers(window, frame, AtomEnum::CARDINAL)?;
        let around = |side: usize| around.get(side).copied().unwrap_or(0) as i32;
        all.push(Standing {
            name: String::from_utf8_lossy(&named.value).into_owned(),
            left: i32::from(at.dst_x) - around(0),
            top: i32::from(at.dst_y) - around(2),
            width: i32::from(size.width) + around(0) + around(1),
            height: i32::from(size.height) + around(2) + around(3),
        });
    }
    Ok(all)
}

/// The window manager places them, and no recording can leave one out.
pub fn place(_: Over, _: &Window) {}

/// Every desktop has its settings elsewhere.
pub fn settings(_: Permission) -> Option<&'static str> {
    None
}
