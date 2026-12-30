//! What a field for people offers besides those it asks the workspace for, and its size in a dialog that is about it.

use super::{Offer, People, Someone};
use crate::look::Paints;
use gpui::{App, BoxShadow, Div, SharedString, Styled, px};

impl People {
    /// Offers these too once a part of their name is typed, with what the list says under it: a group of recipients
    /// that the organization keeps, which the address book does not know.
    pub fn also(&mut self, more: Vec<(Someone, SharedString)>) {
        self.also = more;
    }
    /// As high as the field that a dialog for sharing begins with.
    pub fn tall(mut self) -> Self {
        self.tall = true;
        self
    }
    /// The frame around the field, with the page's measures for such a one.
    pub(super) fn grown(&self, line: Div, focused: bool, cx: &App) -> Div {
        if !self.tall {
            return line;
        }
        let halo = cx.paint().focus_ring.opacity(0.26);
        let halo = BoxShadow::new(px(0.), px(0.), halo).spread_radius(px(3.));
        let line = line.min_h(px(44.)).px(px(9.)).rounded(px(6.));
        line.shadow(if focused { vec![halo] } else { vec![] })
    }
    pub(super) fn also_found(&self, cx: &App) -> Vec<Offer> {
        let query = self.input.read(cx).value().trim().to_lowercase();
        let named = |one: &Someone| !query.is_empty() && one.name.to_lowercase().contains(&query);
        let free = |one: &Someone| {
            !self.without.contains(&one.id) && !self.chosen.iter().any(|other| other.id == one.id)
        };
        let found = self.also.iter().filter(|(one, _)| named(one) && free(one));
        let found = found.map(|(one, under)| Offer::said(one.clone(), under.clone()));
        found.collect()
    }
}
