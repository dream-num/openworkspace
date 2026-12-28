//! Toasts of Windows. The client is no package of the Store: Windows knows it by a name in the person's own registry,
//! which every run writes, with the words and the picture that stand over its toasts. The same name is the process's
//! (`set_app_identity` in `app`), so that toasts, the button on the taskbar and the settings of Windows are one thing.
//!
//! A click is heard by the client that showed the toast. Starting a client by a toast of one that has ended would need a
//! COM server in the registry. Its toasts go with it instead, and what is unread is in the client's own list.

use super::{Allowed, Answer, Done, Heard, Note, Settings, System, Told, toast};
use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::{IPropertyValue, TypedEventHandler},
    UI::Notifications::{
        NotificationSetting, ToastActivatedEventArgs, ToastNotification, ToastNotificationHistory,
        ToastNotificationManager, ToastNotifier,
    },
    Win32::{
        Foundation::HWND,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::{
            Shell::{ITaskbarList3, TaskbarList},
            WindowsAndMessaging::{CreateIconFromResourceEx, DestroyIcon, HICON, LR_DEFAULTCOLOR},
        },
    },
    core::{HSTRING, IInspectable, Interface, Result},
};
use windows_registry::CURRENT_USER;

/// How many Windows keeps of one application.
const MOST: usize = 20;

pub fn prepare(
    id: &str,
    name: &str,
    heard: Heard,
) -> Option<impl FnOnce() -> Toasts + Send + use<>> {
    let (id, name) = (id.to_owned(), name.to_owned());
    Some(move || {
        let _ = register(&id, &name);
        Toasts {
            id: HSTRING::from(&id),
            heard,
            stand: vec![],
        }
    })
}

/// The words and the picture over the toasts. The picture is a file beside the program, where the installer put it.
fn register(id: &str, name: &str) -> windows_registry::Result<()> {
    let key = CURRENT_USER.create(format!(r"Software\Classes\AppUserModelId\{id}"))?;
    key.set_string("DisplayName", name)?;
    let program = std::env::current_exe().ok();
    let icon = program.and_then(|program| Some(program.parent()?.join("open-workspace.png")));
    if let Some(icon) = icon.filter(|icon| icon.is_file()) {
        key.set_string("IconUri", icon.to_string_lossy())?;
    }
    Ok(())
}

pub fn settings(_: &str) -> Option<Settings> {
    Some(Settings::Address("ms-settings:notifications".into()))
}

/// The number stands over the corner of the window's button on the taskbar, as a small picture.
pub fn count(count: usize, window: Option<isize>) {
    if let Some(window) = window {
        let _ = overlay(count, HWND(window as _));
    }
}
fn overlay(count: usize, window: HWND) -> Result<()> {
    let pictures: [&[u8]; 10] = [
        include_bytes!("../../badges/1.png"),
        include_bytes!("../../badges/2.png"),
        include_bytes!("../../badges/3.png"),
        include_bytes!("../../badges/4.png"),
        include_bytes!("../../badges/5.png"),
        include_bytes!("../../badges/6.png"),
        include_bytes!("../../badges/7.png"),
        include_bytes!("../../badges/8.png"),
        include_bytes!("../../badges/9.png"),
        include_bytes!("../../badges/more.png"),
    ];
    // SAFETY: On the main thread, whose COM GPUI has begun. The picture is taken over before it is given back.
    unsafe {
        let bar: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
        bar.HrInit()?;
        if count == 0 {
            return bar.SetOverlayIcon(window, HICON::default(), None);
        }
        let picture = pictures[count.min(pictures.len()) - 1];
        // 0x00030000 is the only version of icons there is.
        let icon = CreateIconFromResourceEx(picture, true, 0x0003_0000, 32, 32, LR_DEFAULTCOLOR)?;
        // The number is read aloud with the button.
        let set = bar.SetOverlayIcon(window, icon, &HSTRING::from(count.to_string()));
        let _ = DestroyIcon(icon);
        set
    }
}

pub struct Toasts {
    id: HSTRING,
    heard: Heard,
    /// What stands, by the note's id. A toast is heard for as long as it is held.
    stand: Vec<(String, ToastNotification)>,
}

impl Toasts {
    fn notifier(&self) -> Result<ToastNotifier> {
        ToastNotificationManager::CreateToastNotifierWithId(&self.id)
    }
    fn history(&self) -> Result<ToastNotificationHistory> {
        ToastNotificationManager::History()
    }

    fn put(&mut self, note: Note) -> Result<()> {
        let words = XmlDocument::new()?;
        words.LoadXml(&HSTRING::from(toast::written(&note)))?;
        let shown = ToastNotification::CreateToastNotification(&words)?;
        shown.SetTag(&HSTRING::from(toast::name(&note.id)))?;
        shown.SetGroup(&HSTRING::from(toast::name(&note.group)))?;
        let (heard, id) = (self.heard.clone(), note.id.clone());
        shown.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
            move |_, how| {
                let done = how.as_ref().map_or(Ok(Done::Opened), pressed)?;
                heard(Answer {
                    id: note.id.clone(),
                    link: note.link.clone(),
                    of: note.of.clone(),
                    done,
                });
                Ok(())
            },
        ))?;
        self.stand.retain(|(known, _)| *known != id);
        if self.stand.len() >= MOST {
            self.stand.remove(0);
        }
        self.notifier()?.Show(&shown)?;
        self.stand.push((id, shown));
        Ok(())
    }

    fn take(&mut self, gone: impl Fn(&str) -> bool) {
        let history = self.history();
        self.stand.retain(|(id, shown)| {
            if !gone(id) {
                return true;
            }
            if let (Ok(history), Ok(tag), Ok(group)) = (&history, shown.Tag(), shown.Group()) {
                let _ = history.RemoveGroupedTagWithId(&tag, &group, &self.id);
            }
            false
        });
    }
    fn clear(&mut self) {
        self.stand.clear();
        if let Ok(history) = self.history() {
            let _ = history.ClearWithId(&self.id);
        }
    }
}

/// Which part of a toast was pressed, and what was written into it.
fn pressed(how: &IInspectable) -> Result<Done> {
    let how: ToastActivatedEventArgs = how.cast()?;
    Ok(match how.Arguments()?.to_string().as_str() {
        toast::READ => Done::Read,
        toast::REPLY => {
            let written = how.UserInput()?.Lookup(&HSTRING::from(toast::REPLY))?;
            let written: IPropertyValue = written.cast()?;
            // The field of a toast ends its lines as Windows does.
            let written = written.GetString()?.to_string();
            let written = written.replace("\r\n", "\n").replace('\r', "\n");
            Done::Replied(written.trim().to_owned())
        }
        _ => Done::Opened,
    })
}

impl System for Toasts {
    fn allowed(&mut self, told: Told) {
        // Windows asks nobody: toasts are on until they are turned off. Before the first one it knows no setting.
        let setting = self.notifier().and_then(|notifier| notifier.Setting());
        let off = setting.is_ok_and(|setting| setting != NotificationSetting::Enabled);
        told(if off { Allowed::No } else { Allowed::Yes });
    }
    fn show(&mut self, note: Note) {
        // One that is refused is in the list of the client all the same.
        let _ = self.put(note);
    }
    fn remove(&mut self, ids: &[String]) {
        self.take(|id| ids.iter().any(|gone| gone == id));
    }
    fn keep(&mut self, ids: &[String]) {
        // With nothing to keep, those of a run that ended without a word go too.
        if ids.is_empty() {
            return self.clear();
        }
        self.take(|id| !ids.iter().any(|kept| kept == id));
    }
    fn end(&mut self) {
        self.clear();
    }
}
