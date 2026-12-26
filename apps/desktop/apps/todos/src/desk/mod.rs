//! The widget of the Workbench's desk (decision 0141): a person's to-dos, finished, moved, worded better and added where
//! they stand. The page's is `modules/calendar/client/TasksWidget.tsx`.

mod acts;
mod draw;
mod lists;
mod tasks;

use gpui::{App, AppContext, Context, Entity, SharedString, Subscription, Window};
use jiff::civil::Date;
use ows_api::todos::{ItemList, ItemListInput, item_list::Item};
use ows_ui::{
    Calls, Loaded, Route, When, Words, Workspace,
    desk::{Frame, Tile, Widget, Write, Wrote, offer},
    open, tile,
};
use std::time::Duration;
use tasks::{Task, by_date, edges, is_mine, made_up};

pub fn widgets() {
    offer(&[Widget {
        // The server's id. What begins with the app's name and a dot is read as the id of a text by the crate's test.
        id: concat!("todos", ".tasks"),
        app: "tasks",
        icon: Some("task_alt"),
        color: 0x3267_daff,
        label: "todos.widget.tasks.label",
        about: "todos.widget.tasks.description",
        view: tile!(Tasks),
    }]);
}

pub struct Tasks {
    frame: Frame,
    open: Loaded<Vec<Task>>,
    /// What was finished today.
    done: Loaded<Vec<Task>>,
    /// What was ticked here stays, struck through, until the desk is left: a list that jumps under the pointer invites
    /// a second mistake.
    ticked: Vec<Task>,
    today: Date,
    /// Answers to an earlier question are not heard.
    turn: usize,
    /// One thing is done at a time: the to-do it is done to, or nothing where one is added.
    busy: Option<Option<String>>,
    /// The line for something new that is always there.
    line: Line,
    /// The one in a span of time, by its place, and the one for a better title, by its to-do.
    adding: Option<(usize, Line)>,
    editing: Option<(String, Line)>,
    _heard: Option<Subscription>,
    _day: gpui::Task<()>,
}
struct Line {
    write: Entity<Write>,
    _heard: Subscription,
}
/// What a line is written for.
#[derive(Clone)]
enum For {
    /// A to-do of today, in the line that stays.
    Today,
    Lane(Option<Date>),
    Title(String),
}

impl Tile for Tasks {
    fn new(frame: Frame, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (open, done) = if frame.sample {
            let (open, done) = made_up(cx);
            (Loaded::Ready(open), Loaded::Ready(done))
        } else {
            (Loaded::Waiting, Loaded::Waiting)
        };
        let mut tile = Self {
            frame,
            open,
            done,
            ticked: vec![],
            today: cx.clock().now().date(),
            turn: 0,
            busy: None,
            line: Self::line(frame, For::Today, "", window, cx),
            adding: None,
            editing: None,
            _heard: (!frame.sample).then(|| cx.follow(&["todos."], Self::read)),
            _day: Self::each_day(cx),
        };
        tile.read(cx);
        tile
    }
    fn frame(&mut self, frame: Frame, _: &mut Window, cx: &mut Context<Self>) {
        // A line belongs to the size it was opened in.
        if frame.size != self.frame.size || frame.compact != self.frame.compact {
            self.adding = None;
            self.editing = None;
        }
        self.frame = frame;
        self.line
            .write
            .update(cx, |write, cx| write.frame(frame, cx));
    }
    fn headline(&self, cx: &App) -> Option<SharedString> {
        let due = self.due(&self.left());
        (due > 0).then(|| cx.text_with("todos.desk.headline", &[("count", due.into())]))
    }
    fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.read(cx);
    }
}

impl Tasks {
    fn line(
        frame: Frame,
        what: For,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Line {
        let (label, action, icon) = match what {
            For::Title(_) => ("todos.desk.title", "ui.save", "arrow_upward"),
            _ => ("todos.desk.add", "todos.desk.addNow", "add"),
        };
        let (label, action) = (cx.text(label), cx.text(action));
        let value = value.to_owned();
        let write = cx.new(|cx| {
            let most = if matches!(what, For::Title(_)) {
                2000
            } else {
                1024
            };
            Write::new(frame, label, action, icon, value, window, cx).most(most)
        });
        let heard = cx.subscribe_in(
            &write,
            window,
            move |tile, _, event, window, cx| match event {
                Wrote::Send(text) => tile.wrote(&what, text.clone(), window, cx),
                Wrote::Cancel => tile.close(&what, cx),
            },
        );
        Line {
            write,
            _heard: heard,
        }
    }
    fn wrote(&mut self, what: &For, text: String, window: &mut Window, cx: &mut Context<Self>) {
        match what {
            For::Title(id) => {
                let known = self.shown();
                match known.iter().find(|task| task.id == *id).cloned() {
                    Some(task) if *task.title != text => self.rename(&task, text, window, cx),
                    _ => self.close(what, cx),
                }
            }
            For::Today => self.add(text, Some(self.today), what.clone(), window, cx),
            For::Lane(date) => self.add(text, *date, what.clone(), window, cx),
        }
    }
    fn close(&mut self, what: &For, cx: &mut Context<Self>) {
        match what {
            For::Today => return,
            For::Lane(_) => self.adding = None,
            For::Title(_) => self.editing = None,
        }
        cx.notify();
    }
    /// The line is told whether what it sent was taken, and one that was opened for it closes.
    fn told(&mut self, what: &For, taken: bool, window: &mut Window, cx: &mut Context<Self>) {
        let line = match what {
            For::Today => Some(&self.line),
            _ if taken => None,
            For::Lane(_) => self.adding.as_ref().map(|(_, line)| line),
            For::Title(_) => self.editing.as_ref().map(|(_, line)| line),
        };
        match line {
            Some(line) => (line.write).update(cx, |write, cx| write.sent(taken, window, cx)),
            None => self.close(what, cx),
        }
    }

    /// Notices that another day has begun.
    fn each_day(cx: &mut Context<Self>) -> gpui::Task<()> {
        cx.spawn(async move |tile, cx| {
            loop {
                (cx.background_executor())
                    .timer(Duration::from_secs(30))
                    .await;
                let told = tile.update(cx, |tile, cx| {
                    let today = cx.clock().now().date();
                    if today != tile.today {
                        tile.today = today;
                        tile.read(cx);
                        cx.notify();
                    }
                });
                if told.is_err() {
                    break;
                }
            }
        })
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        if self.frame.sample {
            return;
        }
        self.turn += 1;
        let turn = self.turn;
        let me = Workspace::of(cx).me.user.id.clone();
        let mine = move |items: Vec<Item>| {
            let mine = items
                .into_iter()
                .filter(|item| is_mine(item, &me))
                .map(Task::of);
            mine.collect::<Vec<_>>()
        };
        let time_zone = cx.clock().zone.iana_name().map(str::to_owned);
        let input = ItemListInput {
            view: Some("open".into()),
            time_zone: time_zone.clone(),
            ..Default::default()
        };
        let own = mine.clone();
        cx.read::<ItemList>("desk open", input, move |tile, answer, cx| {
            if tile.turn == turn {
                tile.open.take(answer.map(|answer| own(answer.items)));
                cx.notify();
            }
        });
        let (from, to) = edges(self.today, cx);
        let input = ItemListInput {
            view: Some("done".into()),
            from,
            to,
            time_zone,
            ..Default::default()
        };
        cx.read::<ItemList>("desk done", input, move |tile, answer, cx| {
            if tile.turn == turn {
                tile.done.take(answer.map(|answer| mine(answer.items)));
                cx.notify();
            }
        });
    }
    fn retry(&mut self, cx: &mut Context<Self>) {
        for list in [&mut self.open, &mut self.done] {
            if matches!(list, Loaded::Failed(_)) {
                *list = Loaded::Waiting;
            }
        }
        self.read(cx);
        cx.notify();
    }

    fn is_ticked(&self, task: &Task) -> bool {
        self.ticked.iter().any(|one| one.id == task.id)
    }
    /// What is to be done, the next first.
    fn left(&self) -> Vec<Task> {
        let open = self.open.ready().into_iter().flatten();
        let mut open: Vec<_> = open.filter(|task| !self.is_ticked(task)).cloned().collect();
        open.sort_by(by_date);
        open
    }
    fn finished(&self) -> Vec<Task> {
        let done = self.done.ready().into_iter().flatten();
        let done = done.filter(|task| !self.is_ticked(task));
        self.ticked.iter().chain(done).cloned().collect()
    }
    fn shown(&self) -> Vec<Task> {
        let mut all = self.left();
        all.extend(self.finished());
        all
    }
    /// How many are due today, or were before.
    fn due(&self, open: &[Task]) -> usize {
        let due = open
            .iter()
            .filter(|task| task.date().is_some_and(|date| date <= self.today));
        due.count()
    }

    fn go(&self, id: Option<&str>, window: &Window, cx: &mut Context<Self>) {
        if self.frame.sample {
            return;
        }
        let route = match id {
            Some(id) => Route::of(["tasks", "item", id]),
            None => Route::of(["tasks"]),
        };
        window.defer(cx, move |window, cx| open(route, window, cx));
    }
}
