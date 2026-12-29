//! What is read out of a connected program: whether it can take a question from here, and which model, effort and speed
//! it answers with. The page's `device-choice.ts`, which this follows.

use super::ALWAYS;
use ows_api::copilot::{
    device_list::{Allowed, Device, Model},
    device_update::Choice,
};
use ows_harness::Kind;
use ows_ui::Words;

/// Why a program does not work now, wherever it is asked from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstacle {
    /// The organization does not allow it.
    Refused,
    /// An administrator stopped this version of it.
    Stopped,
    /// Nobody tried this version, and it does not start as the ones that were tried.
    Untested,
    SignedOut,
    /// It has a key instead of a sign-in, which is missing or no longer valid.
    NoKey,
    Missing,
    Failed,
    /// The organization lets it answer on its own computer alone.
    Organization,
    /// The person has not let it be started from elsewhere.
    Person,
    Offline,
}

impl Obstacle {
    /// The sentence that says it.
    pub fn text(self) -> &'static str {
        match self {
            Self::Refused => "copilot.device.blocked.refused",
            Self::Stopped => "copilot.device.blocked.stopped",
            Self::Untested => "copilot.device.blocked.untested",
            Self::SignedOut => "copilot.device.blocked.signed_out",
            Self::NoKey => "copilot.device.blocked.no_key",
            Self::Missing => "copilot.device.blocked.missing",
            Self::Failed => "copilot.device.blocked.failed",
            Self::Organization => "copilot.device.blocked.organization",
            Self::Person => "copilot.device.blocked.person",
            Self::Offline => "copilot.device.blocked.offline",
        }
    }
}

pub fn trouble(device: &Device, allowed: Option<&Allowed>) -> Option<Obstacle> {
    if allowed.is_none() || device.refused == Some(true) {
        return Some(Obstacle::Refused);
    }
    if device.stopped == Some(true) {
        return Some(Obstacle::Stopped);
    }
    Some(match device.problem.as_deref()? {
        "signed_out" if Kind::of(&device.agent).is_some_and(Kind::has_key) => Obstacle::NoKey,
        "signed_out" => Obstacle::SignedOut,
        "missing" => Obstacle::Missing,
        _ if device.untested == Some(true) => Obstacle::Untested,
        _ => Obstacle::Failed,
    })
}

/// What a program may do on its computer, as one choice. Each includes the one before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Read,
    Changes,
    Outside,
}
impl Level {
    pub const ALL: [Self; 3] = [Self::Read, Self::Changes, Self::Outside];

    pub fn of(changes: bool, outside: bool) -> Self {
        match (changes, outside) {
            (_, true) => Self::Outside,
            (true, _) => Self::Changes,
            _ => Self::Read,
        }
    }
    /// Whether it may change files, and whether it may leave its sandbox.
    pub fn rights(self) -> (bool, bool) {
        (self >= Self::Changes, self == Self::Outside)
    }
    /// What it is called. The last one is the person's own terminal, where the organization allows that.
    pub fn text(self, terminal: bool) -> &'static str {
        match self {
            Self::Read => "copilot.device.level.read",
            Self::Changes => "copilot.device.level.changes",
            Self::Outside if terminal => "copilot.device.level.terminal",
            Self::Outside => "copilot.device.level.outside",
        }
    }
}

/// Whether the organization lets a program run as in its person's own terminal: allowed, and not asked for each step.
/// The contract's `allowsTerminal`.
pub fn allows_terminal(allowed: Option<&Allowed>) -> bool {
    allowed.is_some_and(|allowed| allowed.outside && allowed.asks != ALWAYS)
}
/// Whether a connected program runs so now.
pub fn in_terminal(device: &Device, allowed: Option<&Allowed>) -> bool {
    device.outside && allows_terminal(allowed)
}

/// Why it cannot answer a question that is asked on this computer. One that is connected `here` is on this computer, and
/// needs nobody's leave to be started from elsewhere.
pub fn obstacle(device: &Device, allowed: Option<&Allowed>, here: bool) -> Option<Obstacle> {
    let trouble = trouble(device, allowed);
    if trouble.is_some() || here {
        return trouble;
    }
    if !allowed.is_some_and(|allowed| allowed.remote) {
        Some(Obstacle::Organization)
    } else if !device.remote {
        Some(Obstacle::Person)
    } else {
        (!device.online).then_some(Obstacle::Offline)
    }
}

/// What it answers with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chosen<'a> {
    pub model: Option<&'a Model>,
    pub effort: Option<&'a str>,
    /// Another speed than the ordinary one, by its id and its name.
    pub speed: Option<(&'a str, &'a str)>,
}

/// The person's choice where the program still offers it, and otherwise the default it named, if it named one.
pub fn chosen(device: &Device) -> Chosen<'_> {
    let choice = &device.choice;
    chosen_of(
        &device.models,
        choice.model.as_deref(),
        choice.effort.as_deref(),
        choice.speed.as_deref(),
    )
}
fn chosen_of<'a>(
    models: &'a [Model],
    model: Option<&str>,
    effort: Option<&str>,
    speed: Option<&str>,
) -> Chosen<'a> {
    let named = models.iter().find(|one| Some(one.id.as_str()) == model);
    let Some(model) = named.or_else(|| models.iter().find(|one| one.preset == Some(true))) else {
        return Chosen::default();
    };
    let efforts = model.efforts.iter().flatten();
    let mut speeds = model.speeds.iter().flatten();
    Chosen {
        model: Some(model),
        effort: efforts
            .map(String::as_str)
            .find(|one| Some(*one) == effort)
            .or(model.effort.as_deref()),
        speed: speeds
            .find(|one| Some(one.id.as_str()) == speed)
            .map(|one| (one.id.as_str(), one.name.as_str())),
    }
}

/// One part of what it answers with.
pub enum Change<'a> {
    /// One it does not offer is its own default.
    Model(&'a str),
    Effort(&'a str),
    /// Nothing is the ordinary speed.
    Speed(Option<&'a str>),
}

/// The choice after one of its parts was changed, to be kept whole. What the new model does not offer falls away, and
/// what is the program's own default is left out, so that it follows the program when that changes.
pub fn choose(device: &Device, change: Change) -> Choice {
    let choice = &device.choice;
    let (mut model, mut effort, mut speed) = (
        choice.model.as_deref(),
        choice.effort.as_deref(),
        choice.speed.as_deref(),
    );
    match change {
        Change::Model(id) => model = Some(id),
        Change::Effort(id) => effort = Some(id),
        Change::Speed(id) => speed = id,
    }
    let chosen = chosen_of(&device.models, model, effort, speed);
    let Some(model) = chosen.model else {
        return Choice::default();
    };
    Choice {
        model: (model.preset != Some(true)).then(|| model.id.clone()),
        effort: chosen
            .effort
            .filter(|effort| Some(*effort) != model.effort.as_deref())
            .map(str::to_owned),
        speed: chosen.speed.map(|(id, _)| id.to_owned()),
    }
}

/// The efforts that programs name alike have a word of their own. Any other is shown as the program calls it.
const EFFORTS: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];

pub fn effort_name(id: &str, cx: &impl Words) -> gpui::SharedString {
    match EFFORTS.contains(&id) {
        true => cx.text(&format!("copilot.device.effort.{id}")),
        // As the program calls it, with a capital.
        false => {
            let mut letters = id.chars();
            let first = letters.next().map(|first| first.to_uppercase().to_string());
            (first.unwrap_or_default() + letters.as_str()).into()
        }
    }
}
/// The fast one by its name too: Codex has an id of its own for it.
pub fn speed_name(id: &str, name: &str, cx: &impl Words) -> gpui::SharedString {
    match id == "fast" || name.eq_ignore_ascii_case("fast") {
        true => cx.text("copilot.device.speed.fast"),
        false => name.to_owned().into(),
    }
}

/// The model, the effort and the speed in a line, and the model alone where there is less room.
pub fn wordings(device: &Device, cx: &impl Words) -> [String; 2] {
    let chosen = chosen(device);
    let first = chosen.model.map_or(&device.name, |model| &model.name);
    let mut words = vec![first.clone()];
    words.extend(chosen.effort.map(|id| effort_name(id, cx).to_string()));
    words.extend(
        chosen
            .speed
            .map(|(id, name)| speed_name(id, name, cx).to_string()),
    );
    [words.join(" \u{b7} "), first.clone()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::copilot::device_bind::{Choice2, Speed2};

    fn device() -> Device {
        let fast = Speed2 {
            id: "fast".into(),
            name: "1.5x".into(),
        };
        let model = |id: &str, efforts: &[&str], speeds: Vec<Speed2>| Model {
            id: id.into(),
            name: id.to_uppercase(),
            efforts: Some(efforts.iter().map(|one| (*one).to_owned()).collect()),
            effort: Some("medium".into()),
            speeds: Some(speeds),
            ..Default::default()
        };
        let mut first = model("large", &["low", "medium", "high"], vec![fast]);
        first.preset = Some(true);
        Device {
            name: "Codex".into(),
            online: true,
            models: vec![first, model("small", &["low", "medium"], vec![])],
            ..Default::default()
        }
    }
    fn allowed(remote: bool) -> Allowed {
        Allowed {
            remote,
            ..Default::default()
        }
    }
    fn choice(model: Option<&str>, effort: Option<&str>, speed: Option<&str>) -> Choice {
        Choice {
            model: model.map(Into::into),
            effort: effort.map(Into::into),
            speed: speed.map(Into::into),
        }
    }

    #[test]
    fn one_on_this_computer_needs_nobodys_leave() {
        let mut device = device();
        let (open, closed) = (allowed(true), allowed(false));
        assert_eq!(obstacle(&device, Some(&closed), true), None);
        assert_eq!(
            obstacle(&device, Some(&closed), false),
            Some(Obstacle::Organization)
        );
        assert_eq!(
            obstacle(&device, Some(&open), false),
            Some(Obstacle::Person)
        );
        device.remote = true;
        assert_eq!(obstacle(&device, Some(&open), false), None);
        device.online = false;
        assert_eq!(
            obstacle(&device, Some(&open), false),
            Some(Obstacle::Offline)
        );
        assert_eq!(obstacle(&device, Some(&open), true), None);
    }

    #[test]
    fn what_ails_the_program_comes_first() {
        let mut device = device();
        device.problem = Some("signed_out".into());
        let open = allowed(true);
        assert_eq!(
            obstacle(&device, Some(&open), true),
            Some(Obstacle::SignedOut)
        );
        device.agent = "deepseek".into();
        assert_eq!(obstacle(&device, Some(&open), true), Some(Obstacle::NoKey));
        device.refused = Some(true);
        assert_eq!(
            obstacle(&device, Some(&open), true),
            Some(Obstacle::Refused)
        );
        assert_eq!(obstacle(&device, None, true), Some(Obstacle::Refused));
    }

    #[test]
    fn a_version_can_be_stopped_or_be_new() {
        let mut device = device();
        let open = allowed(true);
        device.problem = Some("failed".into());
        assert_eq!(trouble(&device, Some(&open)), Some(Obstacle::Failed));
        device.untested = Some(true);
        assert_eq!(trouble(&device, Some(&open)), Some(Obstacle::Untested));
        // To be signed out is said before that it is new.
        device.problem = Some("signed_out".into());
        assert_eq!(trouble(&device, Some(&open)), Some(Obstacle::SignedOut));
        device.stopped = Some(true);
        assert_eq!(trouble(&device, Some(&open)), Some(Obstacle::Stopped));
        // One that starts is no trouble for being new.
        device = self::device();
        device.untested = Some(true);
        assert_eq!(trouble(&device, Some(&open)), None);
    }

    #[test]
    fn each_level_includes_the_one_before_it() {
        for level in Level::ALL {
            let (changes, outside) = level.rights();
            assert_eq!(Level::of(changes, outside), level);
            assert!(changes || !outside);
        }
        assert!(Level::Read < Level::Changes && Level::Changes < Level::Outside);
    }

    #[test]
    fn the_last_level_is_the_terminal_unless_every_step_is_asked_for() {
        let mut open = allowed(false);
        let mut device = device();
        device.outside = true;
        assert!(!in_terminal(&device, Some(&open)) && !in_terminal(&device, None));
        open.outside = true;
        assert!(in_terminal(&device, Some(&open)));
        open.asks = ALWAYS.into();
        assert!(!in_terminal(&device, Some(&open)));
        open.asks.clear();
        device.outside = false;
        assert!(!in_terminal(&device, Some(&open)));
        let last = |terminal| Level::Outside.text(terminal);
        assert_ne!(last(true), last(false));
        assert_eq!(Level::Read.text(true), Level::Read.text(false));
    }

    #[test]
    fn what_the_program_does_not_offer_any_more_is_not_chosen() {
        let mut device = device();
        device.choice = Choice2 {
            model: Some("gone".into()),
            effort: Some("xhigh".into()),
            speed: Some("warp".into()),
        };
        let now = chosen(&device);
        assert_eq!(now.model.unwrap().id, "large");
        assert_eq!((now.effort, now.speed), (Some("medium"), None));
        device.models.clear();
        assert_eq!(chosen(&device), Chosen::default());
    }

    #[test]
    fn a_choice_leaves_out_what_is_the_programs_own() {
        let mut device = device();
        assert_eq!(
            choose(&device, Change::Effort("high")),
            choice(None, Some("high"), None)
        );
        assert_eq!(
            choose(&device, Change::Effort("medium")),
            choice(None, None, None)
        );
        assert_eq!(
            choose(&device, Change::Speed(Some("fast"))),
            choice(None, None, Some("fast"))
        );
        device.choice = Choice2 {
            effort: Some("high".into()),
            speed: Some("fast".into()),
            ..Default::default()
        };
        // Its own default, whatever that is now.
        let own = choice(None, Some("high"), Some("fast"));
        assert_eq!(choose(&device, Change::Model("")), own);
        // The small one thinks neither high nor fast.
        assert_eq!(
            choose(&device, Change::Model("small")),
            choice(Some("small"), None, None)
        );
        assert_eq!(
            choose(&device, Change::Speed(None)),
            choice(None, Some("high"), None)
        );
    }

    #[test]
    fn a_line_says_what_there_is_room_for() {
        let mut device = device();
        crate::copilot();
        let said = wordings(&device, &English);
        assert_eq!(said, ["LARGE \u{b7} Medium", "LARGE"]);
        device.choice.speed = Some("fast".into());
        assert_eq!(
            wordings(&device, &English)[0],
            "LARGE \u{b7} Medium \u{b7} Fast"
        );
        device.models.clear();
        assert_eq!(wordings(&device, &English), ["Codex", "Codex"]);
    }
    struct English;
    impl Words for English {
        fn language(&self) -> ows_ui::Language {
            ows_ui::Language::English
        }
    }
}
