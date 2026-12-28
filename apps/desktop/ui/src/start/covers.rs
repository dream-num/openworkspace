//! The pictures of the product's templates. They are the page's, and the workspace has them: a client brings none along,
//! asks once where they are, and keeps on the computer what it was given.

use crate::{Workspace, picture, work};
use gpui::{App, Asset, Image, Window};
use std::{collections::HashMap, future::Future, sync::Arc};

/// Where the workspace says under which addresses its page has them.
const LIST: &str = "/starter-covers.json";

enum Covers {}
/// Whose workspace it is, and after which return of the connection its list is asked for.
type Place = (String, usize);
/// The addresses, by the kind and the id of a template: `sheet/target`.
type List = Arc<HashMap<String, String>>;

impl Asset for Covers {
    type Source = Place;
    type Output = Option<List>;

    fn load(_: Place, cx: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        let api = Workspace::try_of(cx).map(|workspace| workspace.api.clone());
        let answer = work::aside(move || api?.get(LIST).ok().map(Arc::new));
        async move { answer.await.ok().flatten() }
    }
}

/// The picture of a template, `Some(None)` where the workspace has none, and None as long as nothing is known of it.
pub fn cover(
    kind: &str,
    id: &str,
    window: &mut Window,
    cx: &mut App,
) -> Option<Option<Arc<Image>>> {
    let workspace = Workspace::try_of(cx)?;
    let turn = workspace.missing.get(LIST).copied().unwrap_or(0);
    let place = (workspace.account(), turn);
    let Some(list) = window.use_asset::<Covers>(&place, cx)? else {
        // It is asked for again once the workspace is there again.
        let returns = Workspace::hub(cx).read(cx).returns;
        if turn != returns {
            let missing = &mut cx.global_mut::<Workspace>().missing;
            missing.insert(LIST.into(), returns);
            window.request_animation_frame();
        }
        return Some(None);
    };
    match list.get(&format!("{kind}/{id}")) {
        Some(path) => picture::known(path, window, cx),
        None => Some(None),
    }
}
