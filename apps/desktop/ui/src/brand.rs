//! The organization's own look: its name, its marks, its color, its sounds and the links it adds to the apps. The page's
//! is `brand.ts` of `platform/client-core`. The server has worked the color out and refused one that cannot be read; the
//! client lays it over whichever palette the person chose. A corner's shape and a typeface are not taken over: the
//! client writes its corners where it draws them, and measures its texts in the system's face.

use crate::{
    Calls, Named, Workspace,
    look::{self, Look},
    palette::Ramp,
    picture::picture,
    voice::cues::Pack,
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, EntityId, Global, Img, IntoElement, ObjectFit,
    ParentElement, SharedString, Styled, StyledImage, Subscription, Window, div, px,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;

/// What everyone in the organization may read of it.
pub const READ: &str = "admin.brand.get";
const STEPS: [&str; 10] = [
    "50", "100", "200", "300", "400", "500", "600", "700", "800", "900",
];

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct Picture {
    url: String,
}
/// A place the organization leads its people to.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Link {
    pub label: String,
    pub href: String,
}

type Kind = Option<Picture>;

/// What `admin.brand.get` answers, as far as the client draws it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct Worn {
    name: Option<String>,
    shared_logo: Kind,
    shared_logo_dark: Kind,
    logo: Kind,
    logo_dark: Kind,
    mark: Kind,
    mark_dark: Kind,
    sign_in_logo: Kind,
    sign_in_logo_dark: Kind,
    ramp: Option<HashMap<String, String>>,
    sound: Option<String>,
    navigation: Option<Vec<Link>>,
}

/// Which of the organization's pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// The small one, for a place where the logo does not fit.
    Mark,
    /// The system tray follows the compact mark without borrowing a wide header.
    Tray,
    /// The one of a page that somebody enters by.
    Entry,
}

impl Worn {
    fn of(answer: Value) -> Self {
        serde_json::from_value(answer).unwrap_or_default()
    }

    /// All ten shades, or the palette keeps its own.
    fn ramp(&self) -> Option<Ramp> {
        let ramp = self.ramp.as_ref()?;
        let mut shades = [0; STEPS.len()];
        for (shade, step) in shades.iter_mut().zip(STEPS) {
            let color = ramp.get(step)?.strip_prefix('#')?;
            *shade = u32::from_str_radix(color, 16)
                .ok()
                .filter(|_| color.len() == 6)?;
        }
        Some(shades)
    }

    /// The path of a picture in a light or a dark place: a place's own first, and that of every place otherwise.
    fn picture(&self, which: Which, dark: bool) -> Option<&str> {
        // One for the dark is of use there alone, and one without it is the same in both.
        fn own<'a>(light: &'a Kind, night: &'a Kind, dark: bool) -> Option<&'a Picture> {
            night.as_ref().filter(|_| dark).or(light.as_ref())
        }
        let shared = own(&self.shared_logo, &self.shared_logo_dark, dark);
        let shared = shared.or(self.shared_logo_dark.as_ref());
        let one = match which {
            // The logo stands in for the mark where that is all there is, as in the frame of the page.
            Which::Mark => own(&self.mark, &self.mark_dark, dark).or(shared).or(own(
                &self.logo,
                &self.logo_dark,
                dark,
            )),
            Which::Tray => own(&self.mark, &self.mark_dark, dark).or(shared),
            Which::Entry => own(&self.sign_in_logo, &self.sign_in_logo_dark, dark).or(shared),
        };
        // It is the workspace's own, whatever the answer says.
        let path = one?.url.as_str();
        (path.starts_with('/') && !path.starts_with("//")).then_some(path)
    }

    /// A page of the workspace, or an address that is encrypted: nothing else is followed.
    fn links(&self) -> Vec<Link> {
        let links = self.navigation.iter().flatten();
        let leads = |link: &&Link| {
            let label = !link.label.trim().is_empty();
            label && (link.href.starts_with("#/") || link.href.starts_with("https://"))
        };
        links.filter(leads).cloned().collect()
    }
}

/// The one of the workspace that is open, followed while it is.
pub struct Brand {
    worn: Worn,
    _followed: Subscription,
}
struct Kept(EntityId, Entity<Brand>);
impl Global for Kept {}

impl Brand {
    pub fn of(cx: &mut App) -> Entity<Self> {
        if let Some(brand) = Self::known(cx) {
            return brand;
        }
        let brand = Self::make(Worn::default(), cx);
        brand.update(cx, |brand, cx| brand.read(cx));
        brand
    }
    /// Begins with what the workspace said when it was opened, so that no other color is seen first.
    pub fn begin(answer: Option<Value>, cx: &mut App) {
        match answer {
            Some(answer) => {
                let worn = Worn::of(answer);
                look::wear(worn.ramp(), cx);
                Self::make(worn, cx);
            }
            None => drop(Self::of(cx)),
        }
    }
    fn known(cx: &App) -> Option<Entity<Self>> {
        let hub = Workspace::try_of(cx).map(|_| Workspace::hub(cx).entity_id())?;
        let kept = cx.try_global::<Kept>().filter(|kept| kept.0 == hub);
        kept.map(|kept| kept.1.clone())
    }
    fn make(worn: Worn, cx: &mut App) -> Entity<Self> {
        let brand = cx.new(|cx: &mut Context<Self>| Self {
            worn,
            _followed: cx.follow(&["admin.brand."], Self::read),
        });
        let hub = Workspace::hub(cx).entity_id();
        cx.set_global(Kept(hub, brand.clone()));
        brand
    }

    /// Asks again. Without an answer everything stays as it is.
    pub fn read(&mut self, cx: &mut Context<Self>) {
        cx.work(
            |api| api.call_value(READ, &json!({})),
            |this, answer, cx| {
                let Ok(worn) = answer.map(Worn::of) else {
                    return;
                };
                if worn != this.worn {
                    this.worn = worn;
                    look::wear(this.worn.ramp(), cx);
                    cx.notify();
                    cx.refresh_windows();
                }
            },
        );
    }

    pub fn pack(&self) -> Pack {
        Pack::named(self.worn.sound.as_deref().unwrap_or_default())
    }

    /// The tray can outlive every window. Its owner fetches this image without a window.
    pub fn tray(&self, dark: bool) -> Option<&str> {
        self.worn.picture(Which::Tray, dark)
    }
}

/// The organization's name as it writes it, or else as the workspace has it.
pub fn name(cx: &App) -> Option<SharedString> {
    let own = Brand::known(cx).and_then(|brand| said(&brand.read(cx).worn.name));
    let here = || Workspace::try_of(cx)?.me.workspace.as_ref();
    own.or_else(|| here().map(|here| here.name.clone().into()))
}
fn said(name: &Option<String>) -> Option<SharedString> {
    let name = name.as_deref().map(str::trim)?;
    (!name.is_empty()).then(|| name.to_owned().into())
}
pub fn links(cx: &App) -> Vec<Link> {
    Brand::known(cx).map_or(vec![], |brand| brand.read(cx).worn.links())
}

/// One of the organization's pictures, `size` high and as wide as it is up to three times that. None where it has none,
/// and until it is there.
pub fn mark(which: Which, size: f32, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let dark = cx.try_global::<Look>().is_some_and(|look| look.dark);
    let brand = Brand::known(cx)?;
    let path = brand.read(cx).worn.picture(which, dark)?.to_owned();
    let picture = picture(&path, window, cx)?;
    let picture = picture.h(px(size)).max_w(px(size * 3.));
    let picture = picture.object_fit(ObjectFit::Contain);
    let picture = div().relative().flex_none().child(picture);
    Some(picture.named("organization-mark").into_any_element())
}

/// The organization's mark, to fill a circle.
pub fn round(window: &mut Window, cx: &mut App) -> Option<Img> {
    let dark = cx.try_global::<Look>().is_some_and(|look| look.dark);
    let brand = Brand::known(cx)?;
    let path = brand.read(cx).worn.picture(Which::Mark, dark)?.to_owned();
    let picture = picture(&path, window, cx)?.size_full().rounded_full();
    Some(picture.object_fit(ObjectFit::Cover))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worn(answer: Value) -> Worn {
        Worn::of(answer)
    }

    #[test]
    fn a_color_is_taken_whole_or_not_at_all() {
        let shades = |last: &str| {
            let mut ramp: HashMap<_, _> = STEPS.map(|step| (step, "#0b57d0")).into();
            ramp.insert("900", last);
            worn(json!({ "ramp": ramp })).ramp()
        };
        assert_eq!(shades("#102030").unwrap()[9], 0x10_2030);
        for bad in ["red", "#12", "url(x)", "#1020300"] {
            assert_eq!(shades(bad), None, "{bad}");
        }
        assert_eq!(worn(json!({ "ramp": { "600": "#0b57d0" } })).ramp(), None);
        assert_eq!(
            worn(json!({ "ramp": null, "sound": "rhodes" })).ramp(),
            None
        );
    }

    #[test]
    fn a_picture_is_the_places_own_or_that_of_all() {
        let of = |url: &str| json!({ "url": url, "type": "image/png" });
        let all = worn(json!({
            "sharedLogo": of("/all"), "sharedLogoDark": of("/all-dark"),
            "mark": of("/mark"), "signInLogo": null,
        }));
        assert_eq!(all.picture(Which::Mark, false), Some("/mark"));
        // One without a form for the dark is the same there.
        assert_eq!(all.picture(Which::Mark, true), Some("/mark"));
        assert_eq!(all.picture(Which::Entry, false), Some("/all"));
        assert_eq!(all.picture(Which::Entry, true), Some("/all-dark"));
        let dark = worn(json!({ "sharedLogoDark": of("/dark") }));
        assert_eq!(dark.picture(Which::Entry, false), Some("/dark"));
        let logo = worn(json!({ "logo": of("/logo") }));
        assert_eq!(logo.picture(Which::Mark, false), Some("/logo"));
        assert_eq!(logo.picture(Which::Entry, false), None);
        for elsewhere in [
            "https://elsewhere.example/a.png",
            "//elsewhere.example/a.png",
        ] {
            let one = worn(json!({ "mark": of(elsewhere) }));
            assert_eq!(one.picture(Which::Mark, false), None);
        }
    }

    #[test]
    fn the_tray_follows_the_compact_mark_and_its_shared_default() {
        let of = |url: &str| json!({ "url": url });
        let mut brand = worn(json!({
            "mark": of("/mark"), "markDark": of("/night"), "favicon": of("/tab"),
            "sharedLogo": of("/all"), "sharedLogoDark": of("/dark"), "logo": of("/wide"),
        }));
        assert_eq!(brand.picture(Which::Tray, false), Some("/mark"));
        assert_eq!(brand.picture(Which::Tray, true), Some("/night"));
        brand.mark = None;
        assert_eq!(brand.picture(Which::Tray, false), Some("/all"));
        assert_eq!(brand.picture(Which::Tray, true), Some("/night"));
        brand.mark_dark = None;
        assert_eq!(brand.picture(Which::Tray, true), Some("/dark"));
        brand.shared_logo = None;
        assert_eq!(brand.picture(Which::Tray, false), Some("/dark"));
        brand.shared_logo_dark = None;
        assert_eq!(brand.picture(Which::Tray, false), None);
        for url in ["//outside.example/icon", "https://outside.example/icon"] {
            let brand = worn(json!({ "mark": of(url) }));
            assert_eq!(brand.picture(Which::Tray, false), None);
        }
    }

    #[test]
    fn a_link_leads_into_the_workspace_or_is_encrypted() {
        let link = |label: &str, href: &str| json!({ "label": label, "href": href });
        let links = worn(json!({ "navigation": [
            link("Intranet", "https://intranet.example/"), link("Files", "#/drive"),
            link("Script", "javascript:alert(1)"), link("Plain", "http://a.example"), link(" ", "#/x"),
        ] }));
        let labels: Vec<_> = links.links().into_iter().map(|link| link.label).collect();
        assert_eq!(labels, ["Intranet", "Files"]);
        assert!(worn(json!({ "navigation": null })).links().is_empty());
    }
}
