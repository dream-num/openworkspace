//! Commands shared by the shell and the focused view. Only the shell installs global bindings.
//! A page may have a more specific binding, e.g. Link in a composer, or Find in a document.

use crate::main_key;
use gpui::{
    Anchor, AnyElement, AnyWindowHandle, App, Bounds, Context, DismissEvent, Entity, FocusHandle,
    Focusable, IntoElement, ParentElement, Pixels, SharedString, Subscription, Window, anchored,
    deferred, point, px,
};
use gpui_component::menu::PopupMenu;

mod bar;
pub use bar::{HEADINGS, Heading, menu_bar};

gpui::actions!(
    workspace,
    [Quit, FindText, Print, ZoomIn, ZoomOut, ZoomNormal]
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Global,
    Mac,
    Menu,
    Edit,
    Page,
    Chat,
    Mail,
    Calendar,
    Drive,
    Meet,
}

macro_rules! shortcuts {
    ($($name:ident $scope:ident $label:literal => $key:expr),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, gpui::Action)]
        #[action(namespace = workspace, no_json)]
        pub enum Key { $($name),* }

        impl Key {
            pub const ALL: &[Self] = &[$(Self::$name),*];
            pub const fn binding(self) -> &'static str {
                match self { $(Self::$name => $key),* }
            }
            pub const fn label(self) -> &'static str {
                match self { $(Self::$name => $label),* }
            }
            pub const fn scope(self) -> Scope {
                match self { $(Self::$name => Scope::$scope),* }
            }
        }
    };
}

const MAC: bool = cfg!(target_os = "macos");
shortcuts! {
    Search Global "ui.search" => main_key!("k"),
    Jump Global "ui.search" => main_key!("t"),
    New Global "shell.menu.new" => main_key!("n"),
    Back Global "shell.back" => if MAC { "cmd-[" } else { "alt-left" },
    Forward Global "shell.forward" => if MAC { "cmd-]" } else { "alt-right" },
    Assistant Global "shell.menu.assistant" => main_key!("j"),
    Settings Global "shell.settings" => main_key!(","),
    Shortcuts Global "shell.menu.shortcuts" => main_key!("/"),
    Help Global "shell.help" => "f1",
    Close Global "shell.menu.close" => main_key!("w"),
    Fullscreen Global "shell.menu.fullscreen" => if MAC { "ctrl-cmd-f" } else { "f11" },
    Minimize Mac "shell.menu.minimize" => "cmd-m",
    Hide Mac "shell.menu.hide" => "cmd-h",
    HideOthers Mac "shell.menu.hideOthers" => "alt-cmd-h",
    Menu Menu "shell.menu.main" => "f10",
    Quit Menu "window.quit" => main_key!("q"),
    Undo Edit "ui.undo" => main_key!("z"),
    Redo Edit "ui.annotator.redo" => main_key!("shift-z"),
    Cut Edit "shell.menu.cut" => main_key!("x"),
    Copy Edit "ui.copy" => main_key!("c"),
    Paste Edit "shell.menu.paste" => main_key!("v"),
    SelectAll Edit "ui.chooseAll" => main_key!("a"),
    Find Page "shell.menu.find" => main_key!("f"),
    Print Page "files.print" => main_key!("p"),
    ZoomIn Page "ui.annotator.larger" => main_key!("="),
    ZoomOut Page "ui.annotator.smaller" => main_key!("-"),
    Reset Page "files.zoomNormal" => main_key!("0"),
    Previous Chat "shell.menu.previous" => "alt-up",
    Next Chat "shell.menu.next" => "alt-down",
    PreviousUnread Chat "shell.menu.previousUnread" => "alt-shift-up",
    NextUnread Chat "shell.menu.nextUnread" => "alt-shift-down",
    FindChat Chat "chat.searchConversation" => main_key!("f"),
    EditLast Chat "shell.menu.last" => "up",
    Send Chat "chat.send" => "enter",
    Break Chat "shell.menu.break" => "shift-enter",
    SendFormatted Chat "chat.send" => main_key!("enter"),
    Bold Chat "chat.bold" => main_key!("b"),
    Italic Chat "chat.italic" => main_key!("i"),
    Underline Chat "chat.underline" => main_key!("u"),
    Strike Chat "chat.strikethrough" => main_key!("shift-x"),
    Bullets Chat "chat.bulletedList" => main_key!("shift-8"),
    Numbers Chat "chat.numberedList" => main_key!("shift-7"),
    Quote Chat "chat.blockQuote" => main_key!("shift-9"),
    Code Chat "chat.code" => main_key!("shift-c"),
    Link Chat "chat.insertLink" => main_key!("k"),
    Screenshot Chat "chat.capture.screenshot" => main_key!("shift-a"),
    Dictate Chat "chat.voice.dictate" => main_key!("shift-s"),
    Compose Mail "mail.web.compose" => "c",
    Reply Mail "mail.web.reply" => "r",
    ReplyAll Mail "mail.web.replyAll" => "a",
    PassOn Mail "mail.web.forward" => "f",
    Archive Mail "mail.web.archive" => "e",
    SearchMail Mail "ui.search" => "/",
    SendMail Mail "mail.compose.send" => main_key!("enter"),
    UpMail Mail "shell.find.move" => "up",
    DownMail Mail "shell.find.move" => "down",
    OpenMail Mail "shell.find.open" => "enter",
    SelectMail Mail "ui.annotator.select" => "space",
    DeleteMail Mail "mail.web.delete" => "delete",
    Day Calendar "calendar.view.day" => "d",
    Week Calendar "calendar.view.week" => "w",
    Month Calendar "calendar.view.month" => "m",
    Year Calendar "calendar.view.year" => "y",
    Schedule Calendar "calendar.view.schedule" => "a",
    FourDays Calendar "calendar.view.fourDays" => "x",
    Today Calendar "calendar.today" => "t",
    NextPeriod Calendar "calendar.next.schedule" => "j",
    PreviousPeriod Calendar "calendar.previous.schedule" => "k",
    NewEvent Calendar "calendar.newEvent" => "c",
    SearchCalendar Calendar "calendar.search.open" => "/",
    UpDrive Drive "shell.find.move" => "up",
    DownDrive Drive "shell.find.move" => "down",
    LeftDrive Drive "shell.find.move" => "left",
    RightDrive Drive "shell.find.move" => "right",
    OpenDrive Drive "drive.open" => "enter",
    SelectDrive Drive "ui.annotator.select" => "space",
    SelectAllDrive Drive "ui.chooseAll" => main_key!("a"),
    RenameDrive Drive "drive.rename" => "f2",
    DeleteDrive Drive "drive.moveToTrash" => "delete",
    SearchDrive Drive "drive.search" => "/",
    Microphone Meet "meet.devices.microphone" => main_key!("d"),
    Camera Meet "meet.devices.camera" => main_key!("e"),
    Hand Meet "meet.control.raiseHand" => main_key!("shift-h"),
    Share Meet "meet.control.shareScreen" => main_key!("shift-e"),
    Talk Meet "shell.menu.talk" => "space",
}

pub const SLOTS: [&str; 9] = [
    main_key!("1"),
    main_key!("2"),
    main_key!("3"),
    main_key!("4"),
    main_key!("5"),
    main_key!("6"),
    main_key!("7"),
    main_key!("8"),
    main_key!("9"),
];

impl Key {
    pub fn hint(self) -> SharedString {
        hint(self.binding())
    }
    pub fn tip(self, name: &str) -> SharedString {
        format!("{name} ({})", self.hint()).into()
    }
    /// Only these workspace commands may cross the web view boundary. In particular the editor
    /// owns link, subscript, indentation, find and its own list of shortcuts.
    pub fn from_page(self) -> bool {
        matches!(
            self,
            Self::Jump
                | Self::New
                | Self::Assistant
                | Self::Help
                | Self::Close
                | Self::Quit
                | Self::Fullscreen
        ) || (!MAC && matches!(self, Self::Menu | Self::Back | Self::Forward))
    }
}

pub fn hint(binding: &str) -> SharedString {
    let mut keys = vec![];
    let mut rest = binding;
    while let Some((modifier, key)) = rest.split_once('-') {
        if modifier.is_empty() {
            break;
        }
        keys.push(match (modifier, MAC) {
            ("cmd", _) => "⌘",
            ("alt", true) => "⌥",
            ("ctrl", true) => "⌃",
            ("shift", true) => "⇧",
            ("alt", _) => "Alt",
            ("ctrl", _) => "Ctrl",
            ("shift", _) => "Shift",
            _ => modifier,
        });
        rest = key;
    }
    if MAC && keys.starts_with(&["⌘", "⇧"]) {
        keys.swap(0, 1);
    }
    let upper = rest.to_uppercase();
    keys.push(match rest {
        "up" => "↑",
        "down" => "↓",
        "left" => "←",
        "right" => "→",
        "enter" => "↵",
        "space" => "␣",
        _ => &upper,
    });
    keys.join(if MAC { "" } else { "+" }).into()
}

/// F10 opens the first visible button, including the single button in a narrow window.
pub fn window_keys(first: Option<Heading>) -> impl Fn(&Key, &mut Window, &mut App) {
    move |key, window, cx| match (key, first) {
        (Key::Menu, Some(heading)) => heading.open(window, cx),
        _ => window_action(key, window, cx),
    }
}

/// Closing follows the window that received the action, including after another
/// window was brought to the front by a search or settings request.
pub fn window_action(key: &Key, window: &mut Window, cx: &mut App) {
    match key {
        Key::Close => crate::frame::close(window, cx),
        Key::Minimize => window.minimize_window(),
        Key::Fullscreen => window.toggle_fullscreen(),
        _ => cx.propagate(),
    }
}

/// One transient, keyboard-navigable menu in the window that asked for it.
struct Open {
    window: AnyWindowHandle,
    button: Option<Bounds<Pixels>>,
    heading: Option<Heading>,
    focus: Option<FocusHandle>,
    menu: Entity<PopupMenu>,
    _dismiss: Subscription,
}
impl gpui::Global for Open {}

pub fn popup(
    window: &mut Window,
    cx: &mut App,
    button: Option<Bounds<Pixels>>,
    build: impl FnOnce(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu,
) {
    open(window, cx, button, None, build);
}

pub fn menu_popup(
    window: &mut Window,
    cx: &mut App,
    heading: Heading,
    build: impl FnOnce(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu,
) {
    // Moving across headings must leave Edit and the other commands targeting the
    // original field, not the popup that has the keyboard now.
    if let Some(previous) = current(window, cx).filter(|open| open.heading.is_some()) {
        let same = previous.heading == Some(heading);
        let focus = previous.focus.clone();
        cx.remove_global::<Open>();
        if let Some(focus) = focus {
            focus.focus(window, cx);
        }
        if same {
            window.refresh();
            return;
        }
    }
    open(window, cx, None, Some(heading), build);
}

fn open(
    window: &mut Window,
    cx: &mut App,
    button: Option<Bounds<Pixels>>,
    heading: Option<Heading>,
    build: impl FnOnce(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu,
) {
    let focus = window.focused(cx);
    let menu = PopupMenu::build(window, cx, |menu, window, cx| {
        let menu = match focus.clone() {
            Some(handle) => menu.action_context(handle),
            None => menu,
        };
        build(menu, window, cx)
    });
    let dismiss = cx.subscribe(&menu, |menu, _: &DismissEvent, cx| {
        if cx
            .try_global::<Open>()
            .is_some_and(|open| open.menu == menu)
        {
            cx.remove_global::<Open>();
            cx.refresh_windows();
        }
    });
    menu.focus_handle(cx).focus(window, cx);
    cx.set_global(Open {
        window: window.window_handle(),
        button,
        heading,
        focus,
        menu,
        _dismiss: dismiss,
    });
    window.refresh();
}

fn current<'a>(window: &Window, cx: &'a App) -> Option<&'a Open> {
    cx.try_global::<Open>()
        .filter(|open| open.window == window.window_handle())
}

pub fn layer(window: &Window, cx: &App) -> Option<AnyElement> {
    let open = current(window, cx)?;
    open.heading.is_none().then(|| {
        let at = match open.button {
            Some(button) => anchored()
                .attach(button, Anchor::BottomLeft)
                .offset(point(px(0.), px(4.))),
            None => anchored().position(point(px(8.), px(40.))),
        }
        .snap_to_window_with_margin(px(8.));
        deferred(at.child(open.menu.clone()))
            .with_priority(2)
            .into_any_element()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcuts_parse_and_editor_bindings_do_not_escape() {
        for &key in Key::ALL {
            assert!(gpui::Keystroke::parse(key.binding()).is_ok(), "{key:?}");
            assert!(!key.hint().is_empty());
        }
        for key in [
            Key::Search,
            Key::Shortcuts,
            Key::Settings,
            Key::Find,
            Key::Link,
        ] {
            assert!(!key.from_page());
        }
        for key in [Key::Jump, Key::New, Key::Assistant, Key::Help] {
            assert!(key.from_page());
        }
        assert_eq!(Key::Back.from_page(), !MAC);
        assert!(Key::ZoomOut.hint().ends_with('-'));
    }
}
