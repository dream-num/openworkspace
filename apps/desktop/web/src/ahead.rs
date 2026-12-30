//! Fetches what the editors are made of before a person opens a file. The files stay on the computer, and a new version
//! of the page has other ones, so this happens once for each version: some time after the start, in a view nobody sees,
//! which goes as soon as it has them.

use crate::{Part, WebPage, native::Native};
use gpui::{App, AppContext, AsyncWindowContext, Entity, Window};
use ows_client::store::Store;
use ows_ui::{Route, Workspace};
use std::{
    cell::RefCell,
    hash::{DefaultHasher, Hash, Hasher},
    time::Duration,
};

/// How long the client is left alone with its own start.
const AFTER: Duration = Duration::from_secs(20);
const ROUND: Duration = Duration::from_millis(500);
/// How long a slow connection has.
const PATIENCE: Duration = Duration::from_secs(300);
/// The largest beginning of a page.
const MOST: u64 = 1024 * 1024;
const KINDS: &str = "sheet,doc,slide,base,board,pdf";
/// The choice that remembers which version is here.
const MARK: &str = "web.editors";

thread_local! {
    static KEPT_BY: RefCell<Option<Store>> = const { RefCell::new(None) };
}

/// The place of the workspace's page that loads them and shows nothing.
pub fn place() -> Route {
    Route::of(["prepare"]).with("kinds", KINDS)
}

/// To be called when the client begins to show a workspace.
pub fn get_editors(window: &mut Window, cx: &mut App) {
    crate::get_ready(cx);
    crate::send::begin(window, cx);
    let here = Workspace::of(cx);
    if !Native::begin(&here.api.address().to_string()) {
        return;
    }
    KEPT_BY.set(Some(here.store.clone()));
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(AFTER).await;
            let _ = get(cx).await;
        })
        .detach();
}

/// The session is over, and the files went with all else its pages had kept.
pub(crate) fn forget() {
    if let Some(store) = KEPT_BY.take() {
        store.choose(MARK, &"");
    }
}

/// None where there is nothing to do, or it was not to be had this time.
async fn get(cx: &mut AsyncWindowContext) -> Option<()> {
    let (api, store) = cx
        .update(|_, cx| Workspace::try_of(cx).map(|here| (here.api.clone(), here.store.clone())))
        .ok()??;
    let page = cx.background_spawn({
        let api = api.clone();
        async move { api.bytes("/", MOST) }
    });
    // The client's own door has a store of its own for them.
    let keeps = ows_client::gate::keeps_documents(&store);
    let of = format!("{} {keeps}", api.address());
    let version = version(&of, &page.await.ok()?.1);
    if store.choice::<String>(MARK).as_deref() == Some(&version) {
        return None;
    }
    let page: Entity<WebPage> = cx
        .update(|window, cx| cx.new(|cx| WebPage::ahead(Part::default(), window, cx)))
        .ok()?;
    let rounds = PATIENCE.as_millis() / ROUND.as_millis();
    for _ in 0..rounds {
        cx.background_executor().timer(ROUND).await;
        let asked = cx
            .update(|_, cx| {
                // Somebody else is signed in meanwhile, or nobody.
                let still = Workspace::try_of(cx)?.api.address() == api.address();
                still.then(|| page.read(cx).run(DONE))?
            })
            .ok()??;
        if asked.await.ok().flatten().is_some_and(|done| done == "yes") {
            store.choose(MARK, &version);
            return Some(());
        }
    }
    None
}

const DONE: &str = r#"document.documentElement.dataset.prepared ? "yes" : "no""#;

/// A page's beginning names its files, and their names say what they hold.
fn version(address: &str, page: &[u8]) -> String {
    let mut hash = DefaultHasher::new();
    (address, page, KINDS).hash(&mut hash);
    format!("{:016x}", hash.finish())
}

#[cfg(test)]
mod tests {
    use super::version;

    #[test]
    fn another_page_or_address_is_another_version() {
        let one = version("https://work.example.com", b"index-1.js");
        assert_eq!(one, version("https://work.example.com", b"index-1.js"));
        assert_ne!(one, version("https://work.example.com", b"index-2.js"));
        assert_ne!(one, version("https://work.example.org", b"index-1.js"));
    }
}
