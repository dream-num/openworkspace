//! A group that is open, at the right of the groups or in a window of its own.

use crate::shared::*;
use ows_ui::Page;

pub struct One(Option<(String, Entity<Board<Detail>>)>);
impl One {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self(None)
    }
}

impl Page for One {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = route.part(1) else { return };
        let known = self.0.take().filter(|(known, _)| known == id);
        let new = known.is_none();
        let (_, page) = self.0.insert(known.unwrap_or_else(|| {
            let detail =
                |window: &mut Window, cx: &mut Context<_>| Detail::new(id.to_owned(), window, cx);
            let page =
                cx.new(|cx| Board::new(window, cx, detail).stands_alone("groups", place(id)));
            (id.to_owned(), page)
        }));
        let inside = Route {
            path: route.path.iter().skip(2).cloned().collect(),
            query: route.query.clone(),
        };
        // A link leads there also from another tab of the same page.
        if !new || inside != Route::default() {
            page.update(cx, |page, cx| page.go(&inside, window, cx));
        }
        cx.notify();
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        Page::title(self.0.as_ref()?.1.read(cx), cx)
    }
    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, page)) = &self.0 {
            page.update(cx, |page, cx| page.shown(shown, window, cx));
        }
    }
    fn bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (_, page) = self.0.as_ref()?;
        page.update(cx, |page, cx| page.bar(window, cx))
    }
}
impl Render for One {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .children(self.0.as_ref().map(|(_, page)| page.clone()))
    }
}
