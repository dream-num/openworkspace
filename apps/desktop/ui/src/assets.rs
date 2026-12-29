//! What the client draws from: its own icons, and those of the components.

use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let Some(name) = path
            .strip_prefix("symbols/")
            .and_then(|name| name.strip_suffix(".svg"))
        else {
            return gpui_kit_assets::Assets.load(path);
        };
        let name = match name.strip_prefix("large/") {
            None => name,
            Some(name) => match LARGE.binary_search_by_key(&name, |(name, _)| name) {
                Err(_) => name,
                Ok(at) => {
                    let (box_of, path) = ("0 -960 960 960", LARGE[at].1);
                    let drawn = format!(
                        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box_of}"><path d="{path}"/></svg>"#
                    );
                    return Ok(Some(Cow::Owned(drawn.into_bytes())));
                }
            },
        };
        let icon = ICONS.binary_search_by_key(&name, |(name, _)| name);
        debug_assert!(icon.is_ok(), "{name} is not in icons/names.txt");
        Ok(icon.ok().map(|at| Cow::Borrowed(ICONS[at].1)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit_assets::Assets.list(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_icon_has_its_own_form_or_the_small_one() {
        let load = |path: &str| Assets.load(path).unwrap().unwrap();
        assert!(LARGE.is_sorted_by_key(|(name, _)| name));
        assert_ne!(load("symbols/check.svg"), load("symbols/large/check.svg"));
        // The page does not draw it, so that it has one form.
        assert_eq!(
            load("symbols/cloud_off.svg"),
            load("symbols/large/cloud_off.svg")
        );
    }
}
