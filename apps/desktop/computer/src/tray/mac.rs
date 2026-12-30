//! The menu bar of macOS.

use super::{Heard, Line, Shown, Sign};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained, sel,
};
use objc2_app_kit::{
    NSImage, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{
    NSData, NSDictionary, NSNumber, NSObject, NSObjectProtocol, NSSize, NSString, NSUserDefaults,
};
use std::cell::RefCell;

/// The client supplies its own localized Full Screen command. Otherwise AppKit
/// inserts a second one when it recognizes the title of the View menu.
pub fn menu_defaults() {
    let key = NSString::from_str("NSFullScreenMenuItemEverywhere");
    let value = NSNumber::numberWithBool(false);
    let defaults = NSDictionary::from_slices(&[&*key], &[&*value]);
    // SAFETY: The dictionary maps a string to a property list value (a boolean).
    unsafe { NSUserDefaults::standardUserDefaults().registerDefaults(defaults.cast_unchecked()) };
}

/// Apply the native menu settings after GPUI installs a new menu bar.
pub fn app_menus(services: &str, go: isize, windows: isize) {
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let app = objc2_app_kit::NSApplication::sharedApplication(main);
    let Some(bar) = app.mainMenu() else {
        return;
    };
    let submenu = |index| {
        if !(0..bar.numberOfItems()).contains(&index) {
            return None;
        }
        bar.itemAtIndex(index)?.submenu()
    };
    if let Some(menu) = submenu(0)
        && let Some(item) = menu.itemWithTitle(&NSString::from_str(services))
    {
        // AppKit supplies a gear that indents this group of commands.
        item.setImage(None);
    }
    if let Some(menu) = submenu(go) {
        // The shell knows the history. AppKit would enable Back and Forward
        // whenever their shared action handler is present.
        menu.setAutoenablesItems(false);
    }
    if let Some(menu) = submenu(windows) {
        // AppKit maintains the list of windows, including minimized ones.
        app.setWindowsMenu(Some(&menu));
    }
}

/// How large the sign is, as those of the system.
const SIZE: f64 = 18.;

pub struct Tray {
    item: Retained<NSStatusItem>,
    menu: Retained<NSMenu>,
    listener: Retained<Listener>,
    main: MainThreadMarker,
}

impl Tray {
    pub fn new(_: &str, shown: &Shown, heard: Heard) -> Option<Self> {
        let main = MainThreadMarker::new()?;
        let bar = NSStatusBar::systemStatusBar();
        let this = Self {
            item: bar.statusItemWithLength(NSVariableStatusItemLength),
            menu: NSMenu::new(main),
            listener: Listener::new(heard, main),
            main,
        };
        this.item.setMenu(Some(&this.menu));
        this.show(shown);
        Some(this)
    }

    pub fn show(&self, shown: &Shown) {
        if let Some(button) = self.item.button(self.main) {
            let picture =
                NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(picture(shown.sign)));
            if let Some(picture) = &picture {
                picture.setSize(NSSize::new(SIZE, SIZE));
                picture.setTemplate(true);
            }
            button.setImage(picture.as_deref());
            button.setToolTip(Some(&NSString::from_str(&shown.words)));
        }
        let names = shown.lines.iter().map(|line| match line {
            Line::Does(name, _) => Some(*name),
            Line::Apart => None,
        });
        let names: Vec<_> = names.collect();
        // Words that change while the menu is open change in it. It is only made anew where its lines are others.
        let same = *self.listener.ivars().names.borrow() == names;
        if same && self.menu.numberOfItems() == names.len() as isize {
            for (at, line) in shown.lines.iter().enumerate() {
                if let (Line::Does(_, words), Some(item)) =
                    (line, self.menu.itemAtIndex(at as isize))
                {
                    item.setTitle(&NSString::from_str(words));
                }
            }
            return;
        }
        *self.listener.ivars().names.borrow_mut() = names;
        self.menu.removeAllItems();
        for (at, line) in shown.lines.iter().enumerate() {
            self.menu.addItem(&self.line(at, line));
        }
    }

    fn line(&self, at: usize, line: &Line) -> Retained<NSMenuItem> {
        let Line::Does(_, words) = line else {
            return NSMenuItem::separatorItem(self.main);
        };
        let item = NSMenuItem::new(self.main);
        item.setTitle(&NSString::from_str(words));
        item.setTag(at as isize);
        // SAFETY: The listener has the method, which takes the item, and lives as long as the menu.
        unsafe {
            item.setAction(Some(sel!(pressed:)));
            item.setTarget(Some(&self.listener));
        }
        item
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}

fn picture(sign: Sign) -> &'static [u8] {
    match sign {
        Sign::Chat => include_bytes!("../../tray/chat-template.png"),
        Sign::Even => include_bytes!("../../tray/even-template.png"),
        Sign::Works => include_bytes!("../../tray/works-template.png"),
        Sign::Paused => include_bytes!("../../tray/paused-template.png"),
        Sign::Troubled => include_bytes!("../../tray/troubled-template.png"),
    }
}

struct Hears {
    heard: Heard,
    /// What the lines are called, by their places.
    names: RefCell<Vec<Option<&'static str>>>,
}

define_class!(
    // SAFETY: Nothing is asked of a subclass of NSObject, and it is dropped as any other.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Hears]
    struct Listener;

    // SAFETY: It asks nothing.
    unsafe impl NSObjectProtocol for Listener {}

    impl Listener {
        // SAFETY: An action takes what was pressed.
        #[unsafe(method(pressed:))]
        fn pressed(&self, item: &NSMenuItem) {
            let name = usize::try_from(item.tag())
                .ok()
                .and_then(|at| self.ivars().names.borrow().get(at).copied().flatten());
            if let Some(name) = name {
                (self.ivars().heard)(name);
            }
        }
    }
);

impl Listener {
    fn new(heard: Heard, main: MainThreadMarker) -> Retained<Self> {
        let names = RefCell::default();
        let this = Self::alloc(main).set_ivars(Hears { heard, names });
        // SAFETY: `init` of NSObject takes nothing.
        unsafe { msg_send![super(this), init] }
    }
}
