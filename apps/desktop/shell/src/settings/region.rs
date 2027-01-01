//! The person's language, how dates and numbers are written, their time zone, and where they start. The page's is
//! `LanguageAndRegion.tsx` of `modules/localization/client`, whose words and order these are.

use crate::shell::{PREFERENCES, chosen_language, clock};
use gpui::{
    AnyElement, App, Context, Div, Entity, Render, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use gpui_component::{
    Disableable, Sizable,
    button::ButtonVariants,
    input::{InputEvent, InputState},
    select::{SearchableVec, Select, SelectEvent, SelectState},
};
use jiff::tz;
use ows_api::{
    Capability, Value,
    localization::{
        PreferencesGet, PreferencesGetInput, PreferencesGetOutput, PreferencesReset,
        PreferencesUpdate, PreferencesUpdateInput,
        preferences_get::Locked,
        preferences_update::{Changes, FollowDevice, UiLocale},
    },
    models::{LearningErasureRequest, LearningNoticeGet, LearningOptoutSet},
    workspace::{StartpageGet, StartpageSet},
};
use ows_ui::{
    Calls, Loaded, Named, Paints, Sides, When, Words, Workspace,
    fields::tick,
    money::{money, number},
    parts::{
        Waits, Worded, banner, button, column, confirm, failed, quiet, row, small_button,
        small_input, toast, toast_problem, waiting_rows,
    },
    pick::{grouped_choice_button, small_choice_button},
    pieces,
    texts::{self, Language},
    tongue, wording,
    workspace::computers_language,
};
use serde::Deserialize;
use serde_json::{Map, json};

/// Keep the same order as the page's formatRegionChoices, independently of language packs.
fn region_tags(language: Language) -> Vec<&'static str> {
    let mut tags = Vec::new();
    for item in Language::ALL {
        if !tags.contains(&item.tag()) {
            tags.push(item.tag());
        }
        if language == Language::Chinese && item == Language::Chinese {
            tags.extend(["zh-HK", "zh-MO"]);
        }
    }
    tags.push("en-GB");
    tags
}

/// The apps a person can start on, in the page's order.
const STARTS: [&str; 8] = [
    "calendar",
    "tasks",
    "chat",
    "drive",
    "mail",
    "meet",
    "sites",
    "workbench",
];
/// The time the page shows as an example: 15 January 2026 at noon, in UTC.
const EXAMPLE: i64 = 1_768_478_400_000;

/// The same as the generated ones, with one answer for reading and changing, which the server gives alike.
struct Save;
impl Capability for Save {
    const ID: &'static str = PreferencesUpdate::ID;
    type Input = PreferencesUpdateInput;
    type Output = PreferencesGetOutput;
}
struct Reset;
impl Capability for Reset {
    const ID: &'static str = PreferencesReset::ID;
    type Input = Value;
    type Output = PreferencesGetOutput;
}
/// `workspace.startpage.get`: what the person chose, and whether they may.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Start {
    personal_allowed: bool,
    personal_choice: Option<String>,
    company_home_available: bool,
}
/// `models.learning.notice.get`: what AI use leaves behind, and what of it the person does without.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Learning {
    notice: String,
    content_enabled_apps: Vec<String>,
    opt_out: OptOut,
    erased: bool,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct OptOut {
    structure_opt_out: bool,
    content_opt_out: bool,
}
macro_rules! calls {
    ($($name:ident = $as:ty, $output:ty;)*) => {$(
        struct $name;
        impl Capability for $name {
            const ID: &'static str = <$as as Capability>::ID;
            type Input = Value;
            type Output = $output;
        }
    )*};
}
calls! {
    StartGet = StartpageGet, Start;
    StartSet = StartpageSet, Start;
    LearningGet = LearningNoticeGet, Learning;
    LearningSet = LearningOptoutSet, Learning;
    Erase = LearningErasureRequest, Value;
}

/// What the person changed and did not save yet.
#[derive(Clone, Debug, Default, PartialEq)]
struct Draft {
    language: Option<Language>,
    format: Option<String>,
    zone: Option<String>,
    follows: Option<bool>,
}
impl Draft {
    fn changes(&self, seen: &PreferencesGetOutput) -> Changes {
        let now = &seen.preferences;
        let text = |value: Option<String>, version: i64| {
            value.map(|value| UiLocale {
                value,
                expected_version: version,
            })
        };
        let language = self.language.map(|language| language.tag().to_owned());
        Changes {
            ui_locale: text(language, now.ui_locale.version),
            format_locale: text(self.format.clone(), now.format_locale.version),
            time_zone: text(self.zone.clone(), now.time_zone.version),
            follow_device: self.follows.map(|value| FollowDevice {
                value,
                expected_version: now.follow_device.version,
            }),
        }
    }
}

/// The time zone of this computer.
fn own_zone() -> String {
    let zone = tz::TimeZone::system();
    zone.iana_name().unwrap_or("UTC").to_owned()
}
/// The names of the time zones there are, and `shown` where it is none of them.
fn zones(shown: &str) -> Vec<SharedString> {
    let known = tz::db().available().map(|zone| zone.as_str().to_owned());
    let mut names: Vec<_> = known
        .filter(|name| name == "UTC" || name.contains('/'))
        .collect();
    names.push(shown.to_owned());
    names.sort_unstable();
    names.dedup();
    names.into_iter().map(Into::into).collect()
}

type Zones = SelectState<SearchableVec<SharedString>>;

pub struct Region {
    seen: Loaded<PreferencesGetOutput>,
    draft: Draft,
    zones: Entity<Zones>,
    /// A region that is none of the offered ones, by its tag.
    other: Entity<InputState>,
    is_other: bool,
    start: Option<Start>,
    /// The apps a person can start on, by their ids and the text ids of their names.
    starts: Vec<(&'static str, &'static str)>,
    learning: Option<Learning>,
    busy: bool,
    /// Somebody saved since these were read: they are read again before anything is saved over that.
    stale: bool,
    /// The language whose texts are being fetched.
    fetching: Option<Language>,
    /// The one whose texts could not be had, and whether the workspace has none in it.
    missing: Option<(Language, bool)>,
    _heard: Vec<Subscription>,
}

impl Region {
    pub fn new(
        seen: PreferencesGetOutput,
        entries: &[ows_ui::Entry],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let zone = cx.clock().zone.iana_name().unwrap_or("UTC").to_owned();
        let zones = cx.new(|cx| {
            let names = SearchableVec::new(zones(&zone));
            let mut state = SelectState::new(names, None, window, cx).searchable(true);
            state.set_selected_value(&zone.into(), window, cx);
            state
        });
        let hint = cx.text("shell.region.customFormatRegion");
        let other = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = vec![
            cx.subscribe_in(&zones, window, |this, _, event, _, cx| {
                let SelectEvent::Confirm(Some(zone)): &SelectEvent<SearchableVec<SharedString>> =
                    event
                else {
                    return;
                };
                this.draft.zone = Some(zone.to_string());
                cx.notify();
            }),
            cx.subscribe_in(&other, window, |this, field, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.draft.format = Some(field.read(cx).value().trim().to_owned());
                    cx.notify();
                }
            }),
        ];
        Self {
            seen: Loaded::Ready(seen),
            draft: Draft::default(),
            zones,
            other,
            is_other: false,
            start: None,
            starts: Self::starts(entries),
            learning: None,
            busy: false,
            stale: false,
            fetching: None,
            missing: None,
            _heard: heard,
        }
    }

    fn starts(entries: &[ows_ui::Entry]) -> Vec<(&'static str, &'static str)> {
        STARTS
            .into_iter()
            .filter_map(|id| {
                let entry = entries.iter().find(|entry| entry.id == id)?;
                Some((entry.id, entry.name))
            })
            .collect()
    }

    pub(super) fn services(&mut self, entries: &[ows_ui::Entry], cx: &mut Context<Self>) {
        self.starts = Self::starts(entries);
        cx.notify();
    }

    /// Asks again. What the person is changing stays as they see it, and is refused if somebody else changed it too.
    pub fn read(&mut self, window: &Window, cx: &mut Context<Self>) {
        let input = PreferencesGetInput {
            device_time_zone: Some(own_zone()),
            ..Default::default()
        };
        cx.call_in::<PreferencesGet>(window, input, |this, answer, window, cx| {
            if let Ok(seen) = &answer {
                wording::follow(&seen.context.catalog_revision, cx);
            }
            if this.draft == Draft::default() && !this.busy {
                this.seen.take(answer);
                this.show_zone(window, cx);
                this.fetch_missing(window, cx);
            }
        });
        cx.call::<StartGet>(json!({}), |this, answer, _| this.start = answer.ok());
        // There is a notice only where the organization turned that part of its AI on.
        cx.call::<LearningGet>(json!({}), |this, answer, _| this.learning = answer.ok());
    }
    fn show_zone(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(zone) = self.zone() else { return };
        self.zones.update(cx, |zones, cx| {
            let zone = SharedString::from(zone);
            if zones.selected_value() != Some(&zone) {
                zones.set_items(SearchableVec::new(self::zones(&zone)), window, cx);
                zones.set_selected_value(&zone, window, cx);
            }
        });
    }
    /// The zone that holds: one that was fixed, this computer's, or the one that was chosen.
    fn zone(&self) -> Option<String> {
        let now = &self.seen.ready()?.preferences;
        if now.time_zone.locked.is_some() {
            return Some(now.time_zone.value.clone());
        }
        if self.follows() {
            return Some(own_zone());
        }
        let kept = now.time_zone.own.as_ref();
        let kept = kept.or(now.time_zone.configured.as_ref());
        let kept = kept.unwrap_or(&now.time_zone.value);
        Some(self.draft.zone.as_ref().unwrap_or(kept).clone())
    }
    fn follows(&self) -> bool {
        let now = self.seen.ready();
        let now = now.is_some_and(|seen| seen.preferences.follow_device.value);
        self.draft.follows.unwrap_or(now)
    }

    /// Has the texts of a language here before `then` goes on. Where they cannot be had, everything stays as it is.
    fn with_language(
        &mut self,
        language: Language,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        (self.busy, self.fetching, self.missing) = (true, Some(language), None);
        tongue::fetch(language, window, cx, move |this, answer, window, cx| {
            (this.busy, this.fetching) = (false, None);
            match answer {
                Ok(()) => then(this, window, cx),
                Err(error) => this.missing = Some((language, tongue::has_none(&error))),
            }
            cx.notify();
        });
        cx.notify();
    }
    /// Fetches the language that holds where its texts are not here: the client began without them, or it was chosen
    /// elsewhere.
    fn fetch_missing(&mut self, window: &Window, cx: &mut Context<Self>) {
        let language = self.seen.ready().map(|seen| holds(seen, cx));
        if let Some(language) = language.filter(|language| !texts::knows(*language)) {
            self.missing = Some((language, false));
            self.try_again(window, cx);
        }
    }
    /// Tries the language again that could not be had.
    fn try_again(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some((language, _)) = self.missing.filter(|_| !self.busy) else {
            return;
        };
        if self.draft.language == Some(language) {
            return self.save(window, cx);
        }
        self.with_language(language, window, cx, |this, _, cx| {
            if let Some(seen) = this.seen.ready() {
                hold(seen, cx);
                wording::follow(&seen.context.catalog_revision, cx);
            }
        });
    }

    fn save(&mut self, window: &Window, cx: &mut Context<Self>) {
        let unknown = |language: &Language| !texts::knows(*language);
        if let Some(language) = self.draft.language.filter(unknown) {
            if !self.busy {
                self.with_language(language, window, cx, |this, window, cx| {
                    this.save(window, cx);
                });
            }
            return;
        }
        let Some(seen) = self.seen.ready().filter(|_| !self.busy) else {
            return;
        };
        let input = PreferencesUpdateInput {
            device_time_zone: Some(own_zone()),
            expected_workspace: Some(seen.workspace.clone()),
            changes: self.draft.changes(seen),
        };
        self.busy = true;
        cx.call_in::<Save>(window, input, |this, answer, window, cx| {
            this.take(answer, window, cx);
        });
        cx.notify();
    }
    /// Lets one of them follow the organization again.
    fn reset(&mut self, field: Field, window: &Window, cx: &mut Context<Self>) {
        let Some(seen) = self.seen.ready().filter(|_| !self.busy) else {
            return;
        };
        let versions = Map::from_iter([(field.id().to_owned(), field.version(seen).into())]);
        let input = json!({
            "deviceTimeZone": own_zone(),
            "expectedWorkspace": seen.workspace,
            "expectedVersions": versions,
        });
        match field {
            Field::Language => self.draft.language = None,
            Field::Format => (self.draft.format, self.is_other) = (None, false),
            Field::Zone => self.draft.zone = None,
            Field::Follows => self.draft.follows = None,
        }
        self.busy = true;
        cx.call_in::<Reset>(window, input, |this, answer, window, cx| {
            this.take(answer, window, cx);
        });
        cx.notify();
    }
    fn take(
        &mut self,
        answer: Result<PreferencesGetOutput, ows_client::CallError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = false;
        match answer {
            Ok(seen) => {
                (self.draft, self.is_other, self.missing) = (Draft::default(), false, None);
                hold(&seen, cx);
                wording::follow(&seen.context.catalog_revision, cx);
                // What was given back may leave the organization's language, which is not here yet.
                self.seen = Loaded::Ready(seen);
                self.show_zone(window, cx);
                self.fetch_missing(window, cx);
                toast(cx.text("shell.region.saved"), window, cx);
            }
            Err(error) if error.code() == "conflict" => self.stale = true,
            Err(error) => toast_problem(&error, window, cx),
        }
    }
    fn reload(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.stale = false;
        (self.draft, self.is_other) = (Draft::default(), false);
        self.read(window, cx);
    }

    /// What this computer would choose, for whoever chose nothing yet.
    fn suggestion(&self, cx: &App) -> Option<(SharedString, Draft)> {
        let now = &self.seen.ready()?.preferences;
        let own = Language::of_system();
        let fresh = |version: i64, locked: &Option<Locked>| version == 0 && locked.is_none();
        let language = fresh(now.ui_locale.version, &now.ui_locale.locked).then_some(own);
        let format = fresh(now.format_locale.version, &now.format_locale.locked);
        let format = format.then(|| own.tag().to_owned());
        let zone = fresh(now.time_zone.version, &now.time_zone.locked).then(own_zone);
        let names = [
            language.map(|language| language.name().to_owned()),
            format.as_ref().map(|tag| region_name(tag, cx).to_string()),
            zone.clone(),
        ];
        let names: Vec<_> = names.into_iter().flatten().collect();
        let values = names.join(" \u{b7} ");
        let text = cx.text_with(
            "shell.region.suggestion",
            &[("values", values.as_str().into())],
        );
        let draft = Draft {
            language,
            format,
            zone: zone.filter(|_| !self.follows()),
            follows: self.draft.follows,
        };
        (!names.is_empty()).then_some((text, draft))
    }

    fn starts_on(&mut self, id: String, window: &Window, cx: &mut Context<Self>) {
        let id = Some(id).filter(|id| !id.is_empty());
        if let Some(start) = &mut self.start {
            start.personal_choice.clone_from(&id);
        }
        let input = json!({ "scope": "personal", "target": id });
        cx.call_in::<StartSet>(window, input, |this, answer, window, cx| match answer {
            Ok(start) => {
                this.start = Some(start);
                toast(cx.text("shell.start.saved"), window, cx);
            }
            Err(error) => {
                toast_problem(&error, window, cx);
                this.read(window, cx);
            }
        });
        cx.notify();
    }

    fn opts_out(&mut self, change: Value, window: &Window, cx: &mut Context<Self>) {
        self.busy = true;
        cx.call_in::<LearningSet>(window, change, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(learning) => {
                    this.learning = Some(learning);
                    toast(cx.text("shell.learning.saved"), window, cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
        });
        cx.notify();
    }
    fn erase(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity();
        confirm(
            cx.text("shell.learning.eraseTitle"),
            cx.text("shell.learning.eraseBody"),
            cx.text("shell.learning.erase"),
            true,
            move |window, cx| {
                this.update(cx, |_, cx| {
                    let input = json!({ "reason": "Employee self-service erasure" });
                    cx.call_in::<Erase>(window, input, |this, answer, window, cx| match answer {
                        Ok(_) => {
                            this.read(window, cx);
                            toast(cx.text("shell.learning.erased"), window, cx);
                        }
                        Err(error) => toast_problem(&error, window, cx),
                    });
                });
            },
            window,
            cx,
        );
    }
}

/// One of the four, by its name in the workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Language,
    Format,
    Zone,
    Follows,
}
/// Where the value of a field comes from.
struct From<'a> {
    source: &'a str,
    locked: Option<&'a Locked>,
    /// Whether the person chose it themselves.
    own: bool,
}
impl Field {
    fn id(self) -> &'static str {
        match self {
            Self::Language => "uiLocale",
            Self::Format => "formatLocale",
            Self::Zone => "timeZone",
            Self::Follows => "followDevice",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Language => "shell.region.language",
            Self::Format => "shell.region.formatRegion",
            Self::Zone => "shell.region.timeZone",
            Self::Follows => "shell.region.followDevice",
        }
    }
    fn version(self, seen: &PreferencesGetOutput) -> i64 {
        let now = &seen.preferences;
        match self {
            Self::Language => now.ui_locale.version,
            Self::Format => now.format_locale.version,
            Self::Zone => now.time_zone.version,
            Self::Follows => now.follow_device.version,
        }
    }
    fn from(self, seen: &PreferencesGetOutput) -> From<'_> {
        let now = &seen.preferences;
        let one = match self {
            Self::Language => &now.ui_locale,
            Self::Format => &now.format_locale,
            Self::Zone => &now.time_zone,
            Self::Follows => {
                let follows = &now.follow_device;
                return From {
                    source: &follows.source,
                    locked: follows.locked.as_ref(),
                    own: follows.own.is_some(),
                };
            }
        };
        From {
            source: &one.source,
            locked: one.locked.as_ref(),
            own: one.own.is_some(),
        }
    }
    /// The text id that says where it comes from.
    fn source(self, source: &str) -> &'static str {
        match source {
            "default" if self == Self::Format => "shell.region.source.language",
            "default" => "shell.region.source.default",
            "file" | "environment" => "shell.region.source.deployment",
            "department" => "shell.region.source.department",
            "group" => "shell.region.source.group",
            "organization" => "shell.region.source.organization",
            "installation" => "shell.region.source.installation",
            "device" => "shell.region.source.device",
            _ => "shell.region.source.user",
        }
    }
}

fn region_name(tag: &str, cx: &App) -> SharedString {
    let known = cx.language().text_if(&format!("shell.regionName.{tag}"));
    known.unwrap_or_else(|| tag.to_owned().into())
}

/// The language that holds now: a choice that was given back leaves the organization's, or else the computer's.
fn holds(seen: &PreferencesGetOutput, cx: &App) -> Language {
    chosen_language(seen).unwrap_or_else(|| computers_language(cx))
}

/// What was saved holds in this window from here on, and at the next start without a network. A language whose texts
/// are not here waits for them.
fn hold(seen: &PreferencesGetOutput, cx: &mut App) {
    let here = Workspace::of(cx);
    let address = here.api.address().to_string();
    here.store.keep(&address, PREFERENCES, seen);
    let language = Some(holds(seen, cx)).filter(|language| texts::knows(*language));
    let language = language.unwrap_or(cx.language());
    let now = clock(seen, language);
    Workspace::tell_time(now, cx);
    if language != cx.language() {
        Workspace::speak(language, cx);
    }
}

/// How the client writes a number, an amount and a time from now on.
fn preview(cx: &App) -> SharedString {
    let time = cx.clock();
    let day = time.dated(time.at(EXAMPLE).date());
    let time = time.beside(&day, &time.time(EXAMPLE));
    let given = [
        ("number", number(12_345.67, 2).into()),
        ("amount", money(12_345.67, Some("USD")).into()),
        ("time", time.into()),
    ];
    cx.text_with("shell.region.preview", &given)
}

impl Region {
    /// One of the fields: what it is, where its value comes from, and at the right what changes it.
    fn line(
        &self,
        field: Field,
        seen: &PreferencesGetOutput,
        control: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let from = field.from(seen);
        // Nobody chose a language, and the client speaks the one of the computer.
        let computers = field == Field::Language
            && from.source == "default"
            && seen.preferences.ui_locale.value != cx.language().tag();
        let said = match from.locked {
            Some(locked) => cx.text_with(
                "shell.region.locked",
                &[
                    ("by", locked.by.as_str().into()),
                    ("reason", locked.reason.as_str().into()),
                ],
            ),
            _ if field == Field::Language && self.fetching.is_some() => {
                let language = self.fetching.map_or("", Language::name);
                cx.text_with(
                    "shell.region.languageLoading",
                    &[("language", language.into())],
                )
            }
            None if computers => cx.text("shell.region.source.computer"),
            None => cx.text(field.source(from.source)),
        };
        let inherit = (from.own && from.locked.is_none()).then(|| {
            small_button(format!("inherit {}", field.id()))
                .link()
                .worded(cx.text("shell.region.inherit"))
                .disabled(self.busy)
                .on_click(cx.listener(move |this, _, window, cx| this.reset(field, window, cx)))
                .named(format!("inherit {}", field.id()))
        });
        row()
            .min_h(px(60.))
            .py(px(8.))
            // Where there is little room the control stands under the words, as in `pieces::choice`.
            .flex_wrap()
            .gap_x(px(16.))
            .gap_y(px(6.))
            .child(
                column()
                    .flex_1()
                    .min_w(px(140.))
                    .gap(px(1.))
                    .child(
                        div()
                            .font_weight(ows_ui::MEDIUM)
                            .says(cx.text(field.name())),
                    )
                    .child(quiet(said, cx)),
            )
            .children(inherit)
            .child(div().flex_none().max_w_full().child(control))
            .into_any_element()
    }

    fn fields(&self, seen: &PreferencesGetOutput, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let now = &seen.preferences;
        let this = cx.entity().downgrade();
        let language = self.draft.language.unwrap_or_else(|| cx.language());
        let off = self.busy || now.ui_locale.locked.is_some();
        let choose = {
            let this = this.clone();
            let named = |one: Language| (one, SharedString::from(one.name()));
            let (own, others): (Vec<_>, Vec<_>) =
                Language::ALL.into_iter().partition(|one| one.is_brought());
            // As the page has them: those that were read by people who speak them, and those that were not yet.
            let groups = [
                ("shell.region.languagesComplete", own),
                ("shell.region.languagesUnreviewed", others),
            ];
            let groups = groups.map(|(heading, all)| {
                (
                    cx.text(heading),
                    all.into_iter().map(named).collect::<Vec<_>>(),
                )
            });
            grouped_choice_button("language", &language, groups.into(), move |one, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    let same = one == cx.language() && this.has_own_language();
                    this.draft.language = (!same).then_some(one);
                    this.missing = None;
                    cx.notify();
                });
            })
        };
        let mut lines = vec![self.line(Field::Language, seen, held(choose, off), cx)];

        let format = self.draft.format.clone();
        let format = format.unwrap_or_else(|| {
            // What follows the language follows the one that is shown here.
            let follows = now.format_locale.source == "default";
            let shown = follows.then(|| language.tag().to_owned());
            shown.unwrap_or_else(|| now.format_locale.value.clone())
        });
        let tags = region_tags(cx.language());
        let is_other = self.is_other || !tags.contains(&format.as_str());
        let off = self.busy || now.format_locale.locked.is_some();
        let value = if is_other { "" } else { format.as_str() };
        let mut regions: Vec<_> = tags
            .into_iter()
            .map(|tag| (tag.to_owned(), region_name(tag, cx)))
            .collect();
        regions.push((String::new(), cx.text("shell.region.otherFormatRegion")));
        let choose = {
            let this = this.clone();
            small_choice_button(
                "region",
                &value.to_owned(),
                regions,
                move |tag, window, cx| {
                    let _ = this.update(cx, |this, cx| this.write_as(tag, window, cx));
                },
            )
        };
        let other = is_other.then(|| {
            let field = small_input(&self.other, cx)
                .disabled(off)
                .aria_label(cx.text("shell.region.customFormatRegion"));
            div()
                .relative()
                .w(px(240.))
                .child(field)
                .named("other-region")
        });
        let both = row()
            .gap(px(8.))
            .children(other)
            .child(held(choose, off))
            .into_any_element();
        lines.push(self.line(Field::Format, seen, both, cx));

        let follows = self.follows();
        let off = self.busy || follows || now.time_zone.locked.is_some();
        let zones = Select::new(&self.zones)
            .small()
            .h(px(28.))
            .menu_width(px(280.))
            .disabled(off)
            .accessibility_label(cx.text("shell.region.timeZone"));
        let zones = div()
            .relative()
            .w(px(240.))
            .child(zones)
            .named("time-zone")
            .into_any_element();
        lines.push(self.line(Field::Zone, seen, zones, cx));

        let follow = tick(
            "follow-device",
            SharedString::default(),
            follows,
            self.busy || now.follow_device.locked.is_some(),
            move |on, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    let kept = this
                        .seen
                        .ready()
                        .map(|seen| seen.preferences.follow_device.value);
                    this.draft.follows = (kept != Some(on)).then_some(on);
                    this.show_zone(window, cx);
                    cx.notify();
                });
            },
        );
        lines.push(self.line(Field::Follows, seen, follow.into_any_element(), cx));
        lines
    }
    fn has_own_language(&self) -> bool {
        let seen = self.seen.ready();
        seen.is_some_and(|seen| seen.preferences.ui_locale.own.is_some())
    }
    fn write_as(&mut self, tag: String, window: &mut Window, cx: &mut Context<Self>) {
        self.is_other = tag.is_empty();
        if self.is_other {
            let now = self.draft.format.clone().or_else(|| {
                let seen = self.seen.ready()?;
                Some(seen.preferences.format_locale.value.clone())
            });
            let now = now.unwrap_or_default();
            self.other.update(cx, |other, cx| {
                other.set_value(now, window, cx);
                other.focus(window, cx);
            });
        } else {
            let kept = self
                .seen
                .ready()
                .map(|seen| &seen.preferences.format_locale);
            let same = kept.is_some_and(|kept| kept.own.as_ref() == Some(&tag));
            self.draft.format = (!same).then_some(tag);
        }
        cx.notify();
    }

    fn start(&self, start: &Start, cx: &mut Context<Self>) -> Div {
        let company = start.company_home_available;
        let company = company.then(|| ("company", cx.text("shell.start.companyHome")));
        let apps = self.starts.iter().map(|(id, name)| (*id, cx.text(name)));
        let organization = ("", cx.text("shell.start.useOrganization"));
        let choices = [organization].into_iter().chain(company).chain(apps);
        let choices: Vec<_> = choices.map(|(id, name)| (id.to_owned(), name)).collect();
        let chosen = start.personal_choice.clone().unwrap_or_default();
        let this = cx.entity().downgrade();
        let choose = small_choice_button("start", &chosen, choices, move |id, window, cx| {
            let _ = this.update(cx, |this, cx| this.starts_on(id, window, cx));
        });
        let line = pieces::choice(
            cx.text("shell.start.title"),
            Some(cx.text("shell.start.lead")),
            choose,
            cx,
        );
        pieces::group(
            Some(cx.text("shell.start.sectionTitle")),
            vec![line.into_any_element()],
            cx,
        )
    }

    fn learning(&self, learning: &Learning, cx: &mut Context<Self>) -> Div {
        // The words the product has for it are translated; an organization's own stand as they are.
        let theirs = Language::English.text("shell.learning.notice") != learning.notice;
        let notice = if theirs {
            learning.notice.clone().into()
        } else {
            cx.text("shell.learning.notice")
        };
        let apps = learning.content_enabled_apps.join(", ");
        let content = if apps.is_empty() {
            cx.text("shell.learning.contentOff")
        } else {
            cx.text_with(
                "shell.learning.contentOn",
                &[("apps", apps.as_str().into())],
            )
        };
        let off = self.busy || learning.erased;
        let this = cx.entity().downgrade();
        let check = |name: &'static str, text: &str, on: bool, key: &'static str, cx: &App| {
            let this = this.clone();
            let label = cx.text(text);
            let check = tick(
                name,
                SharedString::default(),
                on,
                off,
                move |on, window, cx| {
                    let change = Value::Object(Map::from_iter([(key.to_owned(), on.into())]));
                    let _ = this.update(cx, |this, cx| this.opts_out(change, window, cx));
                },
            );
            pieces::choice(label, None, check, cx).into_any_element()
        };
        let erase = small_button("erase-learning")
            .worded(cx.text("shell.learning.requestErasure"))
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.erase(window, cx)))
            .named("erase-learning");
        let words = column()
            .py(px(12.))
            .gap(px(8.))
            .says(notice)
            .child(quiet(content, cx));
        let lines = vec![
            words.into_any_element(),
            check(
                "opt-out-content",
                "shell.learning.optOutContent",
                learning.opt_out.content_opt_out,
                "contentOptOut",
                cx,
            ),
            check(
                "opt-out-structure",
                "shell.learning.optOutStructure",
                learning.opt_out.structure_opt_out,
                "structureOptOut",
                cx,
            ),
            row().py(px(12.)).child(erase).into_any_element(),
        ];
        pieces::group(Some(cx.text("shell.learning.title")), lines, cx)
    }

    fn form(&self, seen: &PreferencesGetOutput, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let suggestion = self.suggestion(cx).map(|(text, draft)| {
            row()
                .my(px(12.))
                .px(px(12.))
                .py(px(8.))
                .min_h(px(44.))
                .flex_wrap()
                .gap_x(px(12.))
                .gap_y(px(4.))
                .rounded(px(6.))
                .bg(paint.on_surface.opacity(0.05))
                .child(div().flex_1().min_w(px(180.)).says(text))
                .child(
                    small_button("use-suggestion")
                        .link()
                        .worded(cx.text("shell.region.useSuggestion"))
                        .disabled(self.busy)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            (this.draft, this.is_other) = (draft.clone(), false);
                            this.show_zone(window, cx);
                            cx.notify();
                        }))
                        .named("use-suggestion"),
                )
                .into_any_element()
        });
        let waits = self.busy || self.draft == Draft::default();
        let save = row()
            .py(px(12.))
            .gap(px(16.))
            .child(div().flex_1().min_w_0().says(preview(cx)))
            .child(
                button("save-region")
                    .primary()
                    .label(cx.text("shell.region.save"))
                    .loading(self.busy)
                    .waits(waits, cx)
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                    .named("save-region"),
            );
        let mut lines: Vec<_> = suggestion.into_iter().collect();
        lines.extend(self.fields(seen, cx));
        lines.push(save.into_any_element());
        pieces::group(None, lines, cx)
    }
}

/// A choice that cannot be made now: it is seen, and does nothing.
fn held(control: Div, off: bool) -> AnyElement {
    let shade = div().absolute().inset_0().occlude();
    control
        .when(off, |control| control.opacity(0.6).child(shade))
        .into_any_element()
}

impl Render for Region {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let form = match &self.seen {
            Loaded::Waiting => pieces::group(None, vec![waiting_rows(5).into_any_element()], cx),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, window: &mut Window, cx| this.read(window, cx));
                div().child(failed(error, again, cx))
            }
            Loaded::Ready(seen) => {
                let seen = seen.clone();
                self.form(&seen, cx)
            }
        };
        let stale = self.stale.then(|| {
            banner("error", cx.text("shell.region.conflict"), cx).child(
                small_button("reload-region")
                    .worded(cx.text("shell.region.reload"))
                    .on_click(cx.listener(|this, _, window, cx| this.reload(window, cx)))
                    .named("reload-region"),
            )
        });
        let missing = self.missing.map(|(language, has_none)| {
            let said = if has_none {
                "shell.region.languageOwn"
            } else {
                "shell.region.languageFailed"
            };
            let said = cx.text_with(said, &[("language", language.name().into())]);
            let again = small_button("language-again")
                .worded(cx.text("ui.retry"))
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, window, cx| this.try_again(window, cx)))
                .named("language-again");
            banner("error", said, cx).children((!has_none).then_some(again))
        });
        let start = self.start.clone().filter(|start| start.personal_allowed);
        let learning = self.learning.clone();
        column()
            .gap(px(20.))
            .children(stale)
            .children(missing)
            .child(form)
            .children(start.map(|start| self.start(&start, cx)))
            .children(learning.map(|learning| self.learning(&learning, cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_saved_over_the_version_that_was_seen() {
        let mut seen = PreferencesGetOutput::default();
        seen.preferences.time_zone.version = 4;
        let draft = Draft {
            zone: Some("Asia/Tokyo".into()),
            follows: Some(false),
            ..Default::default()
        };
        let changes = draft.changes(&seen);
        let zone = changes.time_zone.expect("the zone was changed");
        assert_eq!(
            (zone.value.as_str(), zone.expected_version),
            ("Asia/Tokyo", 4)
        );
        let follows = changes.follow_device.expect("it follows no more");
        assert_eq!((follows.value, follows.expected_version), (false, 0));
        assert!(changes.ui_locale.is_none() && changes.format_locale.is_none());
    }

    /// The page offers these regions, each by a name in both languages.
    #[test]
    fn every_region_has_a_name() {
        for texts in [
            include_str!("../../texts/en.json"),
            include_str!("../../texts/zh-CN.json"),
        ] {
            for tag in region_tags(Language::Chinese) {
                let id = format!("shell.regionName.{tag}");
                assert!(texts.contains(&format!("\"{id}\"")), "{id}");
            }
        }
    }

    #[test]
    fn simplified_chinese_groups_the_four_formats_without_duplicates() {
        let tags = region_tags(Language::Chinese);
        assert_eq!(&tags[1..5], ["zh-CN", "zh-HK", "zh-MO", "zh-TW"]);
        assert_eq!(tags.len(), Language::ALL.len() + 2);
        assert_eq!(
            region_tags(Language::English).len(),
            Language::ALL.len() + 1
        );
    }

    #[gpui::test]
    fn a_language_that_is_given_back_leaves_the_one_below_it(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            ows_ui::speak(Language::Chinese, cx);
            ows_ui::speak(Language::English, cx);
            let mut seen = PreferencesGetOutput::default();
            let locale = &mut seen.preferences.ui_locale;
            (locale.value, locale.source) = ("en-US".into(), "default".into());
            assert_eq!(holds(&seen, cx), Language::Chinese, "nobody chose one");
            seen.preferences.ui_locale.source = "tenant".into();
            assert_eq!(holds(&seen, cx), Language::English, "the organization's");
        });
    }

    #[test]
    fn the_zones_have_the_one_that_is_shown() {
        assert!(zones("Etc/Unknown").contains(&"Etc/Unknown".into()));
        let all = zones("Asia/Tokyo");
        assert_eq!(all.iter().filter(|zone| *zone == "Asia/Tokyo").count(), 1);
    }
}
