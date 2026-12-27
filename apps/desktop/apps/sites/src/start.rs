//! The templates a site begins with, with the pictures the page shows of them.

use crate::{Sites, cover};
use gpui::{App, Context, Div, Image, ImageFormat, Window};
use ows_ui::start::{About, Grid, Start, Starter, Starts, Tiles, high};
use std::sync::{Arc, LazyLock};

pub const ABOUT: About = About {
    kind: "site",
    texts: "sites",
    without: "sites without templates",
};
/// The width of a template's picture where it is looked at.
const LOOK: f32 = 572.;

/// A template's id, its category and its picture. The names and what is said of them are the client's texts.
macro_rules! templates {
    ($($id:literal $category:literal),* $(,)?) => {
        [$(($id, $category, include_bytes!(concat!(
            "../../../../../modules/sites/client/covers/", $id, ".webp"
        )).as_slice())),*]
    };
}
static TEMPLATES: LazyLock<Vec<Starter>> = LazyLock::new(|| {
    let all = templates![
        "growth" "reports",
        "revenue" "reports",
        "studio" "business",
        "folio" "portfolio",
        "hub" "team",
        "services" "team",
        "negative" "portfolio",
        "lightbox" "portfolio",
        "type" "personal",
        "cinema" "portfolio",
        "projects" "portfolio",
        "advisor" "business",
        "tower" "business",
        "mood" "portfolio",
        "crimson" "portfolio",
        "puppet" "portfolio",
        "valley" "products",
        "blueprint" "products",
        "citrus" "team",
        "launch" "products",
    ];
    all.into_iter()
        .map(|(id, category, picture)| Starter {
            id,
            category,
            picture: Arc::new(Image::from_bytes(ImageFormat::Webp, picture.to_vec())),
        })
        .collect()
});

impl Starts for Sites {
    fn start(&self) -> &Start {
        &self.start
    }
    fn start_mut(&mut self) -> &mut Start {
        &mut self.start
    }
    fn starters(&self) -> &'static [Starter] {
        &TEMPLATES
    }
    fn tiles(&self, width: f32) -> Tiles {
        let grid = Grid::of(width);
        Tiles {
            frame: (grid.tile, high(grid.tile)),
            many: grid.tiles,
            sideways: false,
            seek: 230.,
            foot: 12.,
        }
    }
    fn look(&self, _: &Window) -> (f32, f32) {
        (LOOK, high(LOOK))
    }
    fn unseen(&self, _: &str, (width, _): (f32, f32), _: &App) -> Div {
        cover::drawn(None, width - 2., (7., 7.))
    }
    fn made(&mut self, cx: &mut Context<Self>) {
        self.read(cx);
    }
}

/// The picture of one of the templates.
pub fn picture_of(id: &str) -> Option<Arc<Image>> {
    let mut all = TEMPLATES.iter();
    all.find(|one| one.id == id).map(|one| one.picture.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_are_the_pages() {
        let page = include_str!("../../../../../modules/sites/client/starter-titles.ts");
        let ids: Vec<_> = page
            .lines()
            .filter_map(|line| line.trim().strip_prefix("{ id: \"")?.split('"').next())
            .collect();
        let ours: Vec<_> = TEMPLATES.iter().map(|template| template.id).collect();
        assert_eq!(ours, ids);
        for Starter { id, category, .. } in TEMPLATES.iter() {
            for text in ["template", "subtitle"].map(|of| format!("\"sites.{of}.{id}\"")) {
                assert!(include_str!("../texts/en.json").contains(&text), "{text}");
            }
            let kind = format!("\"ui.start.category.{category}\"");
            let shared = include_str!("../../../ui/texts/en.json");
            assert!(shared.contains(&kind), "{kind}");
        }
    }
}
