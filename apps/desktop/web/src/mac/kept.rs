//! What the pages keep on this computer. The files the page is made of carry their content's hash in their names and
//! never change, so they stay from one start to the next: an editor opens without fetching its twenty megabytes again.
//! Everything else, the session's cookie first, is of one run of the client. The server marks what holds a person's
//! data `no-store`, so none of it is among the files.

use block2::RcBlock;
use objc2::{AnyThread, MainThreadMarker, available, rc::Retained};
use objc2_foundation::{NSDate, NSMutableSet, NSSet, NSString, NSUUID};
use objc2_web_kit::{WKWebsiteDataStore, WKWebsiteDataTypeDiskCache, WKWebsiteDataTypeMemoryCache};
use std::cell::RefCell;

#[derive(Default)]
struct Kept {
    /// Of the workspace the client shows, as soon as it does.
    address: Option<String>,
    /// The store all pages of the workspace share, and the address it is of.
    store: Option<(String, Retained<WKWebsiteDataStore>)>,
    /// What waits until nothing of an earlier run is left. None once that is so.
    waits: Option<Vec<Box<dyn FnOnce()>>>,
}
thread_local! {
    static KEPT: RefCell<Kept> = RefCell::default();
}

/// Whose files are here, before any page is opened: they go with the session even where none was.
pub(super) fn begin(address: &str) {
    KEPT.with_borrow_mut(|kept| kept.address = Some(address.to_owned()));
}

/// The store for the pages of one address.
pub(super) fn store(address: &str, main: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
    let known = KEPT.with_borrow(|kept| {
        let (of, store) = kept.store.as_ref()?;
        (of == address).then(|| store.clone())
    });
    if let Some(store) = known {
        return store;
    }
    let store = open(address, main);
    // SAFETY: Called on the main thread. The store says itself whether it writes to the disk.
    let writes = unsafe { store.isPersistent() };
    KEPT.with_borrow_mut(|kept| {
        kept.store = Some((address.to_owned(), store.clone()));
        kept.waits = writes.then(Vec::new);
    });
    if writes {
        clean(&store, &all_but_files(main), || {
            let waits = KEPT.with_borrow_mut(|kept| kept.waits.take());
            for then in waits.into_iter().flatten() {
                then();
            }
        });
    }
    store
}

/// A store with a name of its own needs macOS 14. Before it, there is the one that every program of this name shares and
/// one in memory, and it is the one in memory.
fn open(address: &str, main: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
    // SAFETY: Called on the main thread with a valid identifier.
    unsafe {
        if keeps() {
            let name = NSString::from_str(&name_of(address));
            let name = NSUUID::initWithUUIDString(NSUUID::alloc(), &name);
            let name = name.expect("the name is a UUID");
            WKWebsiteDataStore::dataStoreForIdentifier(&name, main)
        } else {
            WKWebsiteDataStore::nonPersistentDataStore(main)
        }
    }
}

/// Whether the files stay from one start to the next. A test leaves nothing on the computer, unless it is about that.
pub(super) fn keeps() -> bool {
    let asked = !cfg!(feature = "testing") || std::env::var_os("OWS_KEEP_FILES").is_some();
    asked && available!(macos = 14.0)
}

/// The name of an address's store, a UUID: FNV-1a over 128 bits, which is the same in every version of the client.
fn name_of(address: &str) -> String {
    const START: u128 = 0x6c62272e07bb014262b821756295c58d;
    const PRIME: u128 = 0x0000000001000000000000000000013b;
    let hash = address.bytes().fold(START, |hash, byte| {
        (hash ^ u128::from(byte)).wrapping_mul(PRIME)
    });
    let mut name = format!("{hash:032x}");
    for at in [20, 16, 12, 8] {
        name.insert(at, '-');
    }
    name
}

fn all_but_files(main: MainThreadMarker) -> Retained<NSSet<NSString>> {
    // SAFETY: Called on the main thread; the names are constants of WebKit.
    unsafe {
        let types = NSMutableSet::setWithSet(&WKWebsiteDataStore::allWebsiteDataTypes(main));
        types.removeObject(WKWebsiteDataTypeDiskCache);
        types.removeObject(WKWebsiteDataTypeMemoryCache);
        Retained::into_super(types)
    }
}

fn clean(store: &Retained<WKWebsiteDataStore>, types: &NSSet<NSString>, then: impl Fn() + 'static) {
    // The store lives until it has wiped itself.
    let kept = store.clone();
    let done = RcBlock::new(move || {
        let _ = &kept;
        then();
    });
    // SAFETY: Called on the main thread, where WebKit calls back as well.
    unsafe {
        store.removeDataOfTypes_modifiedSince_completionHandler(
            types,
            &NSDate::distantPast(),
            &done,
        );
    }
}

/// Does something as soon as nothing of an earlier run is left in the store: at once, except right after the start.
pub(super) fn when_clean(then: impl FnOnce() + 'static) {
    let now = KEPT.with_borrow_mut(|kept| match &mut kept.waits {
        Some(waits) => {
            waits.push(Box::new(then));
            None
        }
        None => Some(then),
    });
    if let Some(then) = now {
        then();
    }
}

/// Wipes everything, the files too: avatars and previews, which a browser may keep as well, are among them, and whoever
/// signs out leaves none behind.
pub(super) fn forget(main: MainThreadMarker) {
    let (store, address) = KEPT.with_borrow_mut(|kept| {
        kept.waits = None;
        (kept.store.take(), kept.address.take())
    });
    let store = store.map(|(_, store)| store);
    if let Some(store) = store.or_else(|| Some(open(&address?, main))) {
        // SAFETY: Called on the main thread.
        let types = unsafe { WKWebsiteDataStore::allWebsiteDataTypes(main) };
        clean(&store, &types, || {});
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_address_has_a_store_of_its_own() {
        let one = name_of("https://work.example.com");
        assert_eq!(one, name_of("https://work.example.com"));
        assert_ne!(one, name_of("https://work.example.org"));
        assert_eq!(one.len(), 36);
        assert!(NSUUID::initWithUUIDString(NSUUID::alloc(), &NSString::from_str(&one)).is_some());
    }
}
