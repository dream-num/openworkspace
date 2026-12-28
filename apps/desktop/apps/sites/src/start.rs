//! The templates a site begins with.

use crate::{Sites, cover};
use gpui::{App, Context, Div, Window};
use ows_ui::start::{About, Grid, Start, Starter, Starts, Tiles, high};

pub const ABOUT: About = About {
    kind: "site",
    texts: "sites",
    without: "sites without templates",
};
/// The width of a template's picture where it is looked at.
const LOOK: f32 = 572.;

/// A template's id and its category. The names and what is said of them are the client's texts.
macro_rules! templates {
    ($($id:literal $category:literal),* $(,)?) => {
        [$(Starter { id: $id, category: $category }),*]
    };
}
static TEMPLATES: [Starter; 20] = templates![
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
        cover::small(None, width - 2., (7., 7.))
    }
    fn made(&mut self, cx: &mut Context<Self>) {
        self.read(cx);
    }
}

/// Whether something is one of the templates.
pub fn is_template(id: &str) -> bool {
    TEMPLATES.iter().any(|one| one.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn templates_are_the_pages() {
        let page = ows_page::flat(include_str!(
            "../../../../../modules/sites/client/starter-titles.ts"
        ));
        let each = page.split("{ id: \"").skip(1);
        let ids: Vec<_> = each.filter_map(|one| one.split('"').next()).collect();
        let ours: Vec<_> = TEMPLATES.iter().map(|template| template.id).collect();
        assert_eq!(ours, ids);
        let covers = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../../modules/sites/client/covers"
        );
        for Starter { id, category } in &TEMPLATES {
            // The workspace names its picture by the id.
            assert!(
                Path::new(covers).join(format!("{id}.webp")).exists(),
                "{id}"
            );

            for text in ["template", "subtitle"].map(|of| format!("\"sites.{of}.{id}\"")) {
                assert!(include_str!("../texts/en.json").contains(&text), "{text}");
            }
            let kind = format!("\"ui.start.category.{category}\"");
            let shared = include_str!("../../../ui/texts/en.json");
            assert!(shared.contains(&kind), "{kind}");
        }
    }
}
