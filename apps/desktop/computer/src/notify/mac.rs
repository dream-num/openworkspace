//! The notification center of macOS. GPUI speaks to it too, and knows neither the number on the icon, groups, an answer
//! in place nor whether the person was asked: this is the one the client uses, and it hears the clicks.

use super::{Allowed, Answer, Done, Heard, Note, Reply, Settings, System, Told, written};
use block2::RcBlock;
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, define_class, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{Bool, ProtocolObject},
};
use objc2_app_kit::NSApplication;
use objc2_foundation::{
    NSArray, NSBundle, NSDictionary, NSError, NSObject, NSObjectProtocol, NSSet, NSString,
};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationAction, UNNotificationActionOptions, UNNotificationCategory,
    UNNotificationCategoryOptions, UNNotificationDefaultActionIdentifier,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSettings, UNNotificationSound, UNTextInputNotificationAction,
    UNTextInputNotificationResponse, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use std::{cell::Cell, ptr::NonNull};

const READ: &str = "read";
const REPLY: &str = "reply";
/// What a note carries with it, since the client that hears the click may have been started by it.
const LINK: &str = "link";
const OF: &str = "of";

/// Sets who hears the clicks, which the system wants to know while the program starts, and leaves the rest to the thread
/// that speaks to the service.
pub fn prepare(_: &str, _: &str, heard: Heard) -> Option<impl FnOnce() -> Mac + Send + use<>> {
    // Outside of an application the framework ends the program.
    NSBundle::mainBundle().bundleIdentifier()?;
    let listener = Listener::new(heard);
    let center = UNUserNotificationCenter::currentNotificationCenter();
    center.setDelegate(Some(ProtocolObject::from_ref(&*listener)));
    // The center does not hold it, and it is needed until the program ends.
    std::mem::forget(listener);
    Some(Mac::new)
}

/// The Dock shows it while the client runs. Where the person has turned the badge off, macOS does not draw it.
pub fn count(count: usize, _: Option<isize>) {
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let words = written(count).map(|words| NSString::from_str(&words));
    let tile = NSApplication::sharedApplication(main).dockTile();
    tile.setBadgeLabel(words.as_deref());
}

pub fn settings(id: &str) -> Option<Settings> {
    let pane = "x-apple.systempreferences:com.apple.Notifications-Settings.extension";
    Some(Settings::Address(format!("{pane}?id={id}")))
}

pub struct Mac {
    center: Retained<UNUserNotificationCenter>,
    /// Which buttons a note has, by their words. The system takes all of them at once, every time.
    categories: Vec<(Buttons, Retained<UNNotificationCategory>)>,
}
type Buttons = (Option<String>, Option<Reply>);

impl Mac {
    fn new() -> Self {
        Self {
            center: UNUserNotificationCenter::currentNotificationCenter(),
            categories: vec![],
        }
    }

    /// The name of what has these buttons.
    fn category(&mut self, buttons: Buttons) -> Retained<NSString> {
        let known = self.categories.iter().find(|(known, _)| *known == buttons);
        if let Some((_, category)) = known {
            return category.identifier();
        }
        let mut actions = vec![];
        if let Some(reply) = &buttons.1 {
            let action = UNTextInputNotificationAction::actionWithIdentifier_title_options_textInputButtonTitle_textInputPlaceholder(
                &NSString::from_str(REPLY),
                &NSString::from_str(&reply.label),
                UNNotificationActionOptions::empty(),
                &NSString::from_str(&reply.send),
                &NSString::from_str(&reply.hint),
            );
            actions.push(Retained::into_super(action));
        }
        if let Some(read) = &buttons.0 {
            actions.push(UNNotificationAction::actionWithIdentifier_title_options(
                &NSString::from_str(READ),
                &NSString::from_str(read),
                UNNotificationActionOptions::empty(),
            ));
        }
        let name = NSString::from_str(&format!("buttons-{}", self.categories.len()));
        let category =
            UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
                &name,
                &NSArray::from_retained_slice(&actions),
                &NSArray::new(),
                UNNotificationCategoryOptions::empty(),
            );
        self.categories.push((buttons, category));
        let all: Vec<_> = self.categories.iter().map(|(_, it)| it.clone()).collect();
        self.center
            .setNotificationCategories(&NSSet::from_retained_slice(&all));
        name
    }
}

/// The center calls back once, and the block may be called again and again: what is told is taken out of it.
fn once(told: Told) -> impl Fn(Allowed) {
    let told = Cell::new(Some(told));
    move |allowed| {
        if let Some(told) = told.take() {
            told(allowed);
        }
    }
}

/// How the system's settings stand.
fn stands(center: &UNUserNotificationCenter, told: Told) {
    let told = once(told);
    let block = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        // SAFETY: The settings are there for as long as the call.
        let status = unsafe { settings.as_ref() }.authorizationStatus();
        told(match status {
            UNAuthorizationStatus::NotDetermined => Allowed::Unasked,
            UNAuthorizationStatus::Denied => Allowed::No,
            _ => Allowed::Yes,
        });
    });
    center.getNotificationSettingsWithCompletionHandler(&block);
}

impl System for Mac {
    fn allowed(&mut self, told: Told) {
        stands(&self.center, told);
    }

    fn ask(&mut self, told: Told) {
        let told = Cell::new(Some(told));
        // What it says here is not what holds: a question that went away by itself was answered with an error and "no"
        // while the settings said "yes".
        let block = RcBlock::new(move |_: Bool, _: *mut NSError| {
            if let Some(told) = told.take() {
                stands(&UNUserNotificationCenter::currentNotificationCenter(), told);
            }
        });
        let options = UNAuthorizationOptions::Alert
            | UNAuthorizationOptions::Sound
            | UNAuthorizationOptions::Badge;
        self.center
            .requestAuthorizationWithOptions_completionHandler(options, &block);
    }

    fn show(&mut self, note: Note) {
        autoreleasepool(|_| {
            let content = UNMutableNotificationContent::new();
            content.setTitle(&NSString::from_str(&note.title));
            content.setBody(&NSString::from_str(&note.body));
            content.setThreadIdentifier(&NSString::from_str(&note.group));
            if note.read.is_some() || note.reply.is_some() {
                content.setCategoryIdentifier(&self.category((note.read, note.reply)));
            }
            if note.sounds {
                content.setSound(Some(&UNNotificationSound::defaultSound()));
            }
            let (names, words) = ([LINK, OF], [&note.link, &note.of]);
            let names = names.map(NSString::from_str);
            let words = words.map(|word| NSString::from_str(word));
            let carried = NSDictionary::from_slices(
                &names.each_ref().map(|name| &**name),
                &words.each_ref().map(|word| &**word),
            );
            // SAFETY: Words by words, which a note may carry: it is only looked at as what it is, a dictionary.
            unsafe { content.setUserInfo(carried.cast_unchecked()) };
            let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
                &NSString::from_str(&note.id),
                &content,
                None,
            );
            // One that is refused is in the list of the client all the same.
            self.center
                .addNotificationRequest_withCompletionHandler(&request, None);
        });
    }

    fn remove(&mut self, ids: &[String]) {
        autoreleasepool(|_| {
            let ids: Vec<_> = ids.iter().map(|id| NSString::from_str(id)).collect();
            let ids = NSArray::from_retained_slice(&ids);
            self.center
                .removeDeliveredNotificationsWithIdentifiers(&ids);
        });
    }

    fn keep(&mut self, ids: &[String]) {
        if ids.is_empty() {
            return self.center.removeAllDeliveredNotifications();
        }
        let (center, kept) = (self.center.clone(), ids.to_vec());
        let block = RcBlock::new(move |stand: NonNull<NSArray<UNNotification>>| {
            // SAFETY: The list is there for as long as the call.
            let stand = unsafe { stand.as_ref() };
            let names = stand.iter().map(|note| note.request().identifier());
            let gone: Vec<_> = names
                .filter(|name| !kept.contains(&name.to_string()))
                .collect();
            center
                .removeDeliveredNotificationsWithIdentifiers(&NSArray::from_retained_slice(&gone));
        });
        self.center
            .getDeliveredNotificationsWithCompletionHandler(&block);
    }
}

struct Hears {
    heard: Heard,
}

define_class!(
    // SAFETY: `NSObject` asks nothing of what is built on it, and this has no `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "OpenWorkspaceNotificationListener"]
    #[ivars = Hears]
    struct Listener;

    unsafe impl NSObjectProtocol for Listener {}

    unsafe impl UNUserNotificationCenterDelegate for Listener {
        // The person pressed a note or one of its buttons, on whichever thread the system says it.
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn pressed(
            &self,
            _: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            done: &block2::DynBlock<dyn Fn()>,
        ) {
            if let Some(answer) = answer(response) {
                (self.ivars().heard)(answer);
            }
            done.call(());
        }

        // Without this macOS shows nothing while the client is in front. What is told is decided before.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn shown_in_front(
            &self,
            _: &UNUserNotificationCenter,
            _: &UNNotification,
            show: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            show.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }
    }
);
impl Listener {
    fn new(heard: Heard) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Hears { heard });
        // SAFETY: `init` is what an object of `NSObject` is made with.
        unsafe { msg_send![super(this), init] }
    }
}

fn answer(response: &UNNotificationResponse) -> Option<Answer> {
    let request = response.notification().request();
    let carried = request.content().userInfo();
    let word = |name: &str| {
        let word = carried.objectForKey(&NSString::from_str(name))?;
        Some(word.downcast_ref::<NSString>()?.to_string())
    };
    let action = response.actionIdentifier();
    // SAFETY: A constant of the framework.
    let opened = *action == *unsafe { UNNotificationDefaultActionIdentifier };
    let done = match action.to_string().as_str() {
        _ if opened => Done::Opened,
        READ => Done::Read,
        REPLY => {
            let written = response.downcast_ref::<UNTextInputNotificationResponse>()?;
            Done::Replied(written.userText().to_string())
        }
        _ => return None,
    };
    Some(Answer {
        id: request.identifier().to_string(),
        link: word(LINK).unwrap_or_default(),
        of: word(OF).unwrap_or_default(),
        done,
    })
}
