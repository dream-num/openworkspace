//! A site as those see it who only read it: the published one, or a version of its draft. The page draws it, in frames
//! of the origin that the workspace names for it. It stands at the right of the sites, or in a window of its own.

use crate::{Sites, place};
use gpui::{AnyElement, App, Global, IntoElement, SharedString, Task};
use ows_api::sites::project_list::Project as Site;
use ows_ui::{Route, Words, parts::icon_button};
use ows_web::{Part, Stands, origins_of_site};

/// The sites as they were listed last, for the name of the one that is seen and for who may edit it.
#[derive(Default)]
struct Known(Vec<Site>);
impl Global for Known {}

pub fn know(sites: &[Site], cx: &mut App) {
    cx.set_global(Known(sites.to_vec()));
}

/// The site that an address leads to: `sites/view/<site>`, `sites/preview/<site>/<version>` and `sites/<site>`, by its
/// id or by the name it is published at.
pub fn site_of(route: &Route) -> Option<&str> {
    match route.part(0) {
        Some("file") => return route.part(1),
        Some("sites") => {}
        _ => return None,
    }
    match route.part(1)? {
        "view" | "preview" => route.part(2),
        site => Some(site),
    }
}
/// Whether such a name is this site's.
pub fn is(site: &Site, named: &str) -> bool {
    site.id == named || site.address.as_deref() == Some(named)
}
fn known<'a>(route: &Route, cx: &'a App) -> Option<&'a Site> {
    let named = site_of(route)?;
    let mut sites = cx.try_global::<Known>()?.0.iter();
    sites.find(|site| is(site, named))
}

pub struct Seen;

impl Stands for Seen {
    const APP: &'static str = "sites";

    fn parts(route: &Route) -> usize {
        match route.part(1) {
            Some("view" | "preview") => 3,
            _ => 2,
        }
    }
    fn part() -> Part {
        Part {
            until: Some("iframe, .ss-frame-message, .message"),
            ..Part::default()
        }
    }
    fn frames(route: &Route, cx: &mut App) -> Option<Task<Vec<String>>> {
        let site = site_of(route).unwrap_or_default().to_owned();
        let origins = origins_of_site(&site, cx);
        Some(origins)
    }
    fn called(route: &Route, cx: &App) -> SharedString {
        match known(route, cx) {
            Some(site) => site.name.clone().into(),
            None => cx.text("sites.one"),
        }
    }
    fn acts(route: &Route, cx: &App) -> Vec<AnyElement> {
        let Some(site) = known(route, cx) else {
            return vec![];
        };
        let to = Sites::about(&site.id);
        let about = icon_button("about", "info", cx.text("sites.details"))
            .on_click(move |_, window, cx| ows_ui::open(to.clone(), window, cx));
        let edit = site.access.can_edit.then(|| {
            let to = Route::of(["file", &site.id]);
            let edit = icon_button("edit", "edit", cx.text("sites.edit"))
                .on_click(move |_, window, cx| ows_ui::open(to.clone(), window, cx));
            place("edit", edit).into_any_element()
        });
        let about = place("about", about).into_any_element();
        [Some(about), edit].into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_names_its_site() {
        let of = |link: &str| {
            let route = Route::parse(link, "http://127.0.0.1").expect("a route");
            (site_of(&route).map(str::to_owned), Seen::parts(&route))
        };
        assert_eq!(of("#/sites/view/s1/about"), (Some("s1".into()), 3));
        assert_eq!(of("#/sites/preview/s1/3"), (Some("s1".into()), 3));
        assert_eq!(of("#/sites/s1"), (Some("s1".into()), 2));
        assert_eq!(of("#/file/s1").0, Some("s1".into()));
        assert_eq!(of("#/sites").0, None);
        assert_eq!(of("#/forms/s1").0, None);
    }
}
