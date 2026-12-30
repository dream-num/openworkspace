//! Pictures of any places of the client, to look at them and to lay them beside the page's: `OWS_SCREENS` names a file
//! with a list of `{"name", "route", "clicks"}`, where `route` is the page's own address, `#/tasks`, and `clicks` what
//! is done there first. A name of the tour is clicked, and `hover`, `right`, `double` and `take` do that with one. What
//! is taken goes `carry 200 40` and is let go with `drop`. `write some words` types, `keys escape` presses, `scroll desk
//! 400` goes down, `pass 3` waits, as for a scroll bar to go, and `shot more` takes a picture on the way, after the
//! place's own name. `OWS_LOOKS` are the palettes, such as `clear:light,clear:dark`, `OWS_LANGUAGE` the language,
//! `OWS_SIZE` the window, `1440x900`, and `OWS_PART=1/4` takes every fourth place, so that several go at once.
//! `OWS_NAMES` prints what can be clicked. It checks nothing: a place that is not there says so.

use super::tour;
use gpui::App;
use gpui_component::WindowExt;
use ows_ui::{Entry, Language, Route, open, tour::Tour};
use std::{env, fs, time::Duration};

/// The page's pictures are taken in a window of the same size.
const SCREEN: (f32, f32) = (1440., 900.);

struct Screen {
    name: String,
    route: String,
    clicks: Vec<String>,
}
impl Screen {
    fn read(value: &serde_json::Value) -> Self {
        let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
        let clicks = value["clicks"].as_array().into_iter().flatten();
        Self {
            name: text("name"),
            route: text("route"),
            clicks: clicks
                .filter_map(|click| Some(click.as_str()?.to_owned()))
                .collect(),
        }
    }
}

fn settle(tour: &mut Tour, long: u64) {
    tour.pass(Duration::from_millis(long));
    for _ in 0..40 {
        if !tour.sees("waiting") {
            break;
        }
        tour.pass(Duration::from_millis(100));
    }
    tour.pass(Duration::from_millis(250));
}

/// Does one step of a place, or answers what it did not find.
fn act(tour: &mut Tour, step: &str, screen: &str) -> Result<(), String> {
    let find = |tour: &mut Tour, name: &str| {
        let there = tour.names().iter().any(|one| one == name);
        let found = there.then(|| name.to_owned()).or_else(|| tour.first(name));
        found.ok_or_else(|| name.to_owned())
    };
    let number = |text: &str| text.parse::<f32>().expect("a number");
    let (verb, rest) = step.split_once(' ').unwrap_or((step, ""));
    match verb {
        "write" => tour.write(rest),
        "keys" => tour.keys(rest),
        "pass" => tour.pass(Duration::from_secs_f32(number(rest))),
        "shot" => {
            tour.shot(&format!("{screen}-{rest}"));
            return Ok(());
        }
        "hover" | "right" | "double" | "take" => {
            let name = find(tour, rest)?;
            match verb {
                "hover" => tour.hover(&name),
                "right" => tour.right_click(&name),
                "double" => tour.double_click(&name),
                _ => tour.take_up(&name),
            }
        }
        "carry" => {
            let (right, down) = rest.split_once(' ').expect("right and down");
            tour.carry_by(number(right), number(down));
        }
        "drop" => tour.let_go(),
        "scroll" => {
            let (name, down) = rest.rsplit_once(' ').expect("what and how far");
            let name = find(tour, name)?;
            tour.scroll(&name, number(down));
        }
        _ => {
            let name = find(tour, step)?;
            tour.click(&name);
        }
    }
    settle(tour, 400);
    Ok(())
}

/// Takes the pictures of the places that the file of `OWS_SCREENS` names, with the apps of `entries`.
pub fn screens(entries: fn() -> Vec<Entry>, begin: fn(&mut App)) {
    let Ok(list) = env::var("OWS_SCREENS") else {
        return;
    };
    let list = fs::read_to_string(list).expect("the list of places is there");
    let list: Vec<serde_json::Value> = serde_json::from_str(&list).expect("a list of places");
    let list: Vec<_> = list.iter().map(Screen::read).collect();
    let part = env::var("OWS_PART").unwrap_or_else(|_| "1/1".into());
    let (part, of) = part.split_once('/').expect("a part, such as 1/4");
    let (part, of): (usize, usize) = (part.parse().unwrap(), of.parse().unwrap());
    let looks = env::var("OWS_LOOKS").unwrap_or_else(|_| "clear:light,clear:dark".into());
    let language = env::var("OWS_LANGUAGE").unwrap_or_else(|_| "zh-CN".into());
    let language = Language::of([language]);
    let size = env::var("OWS_SIZE").ok().map_or(SCREEN, |size| {
        let (wide, high) = size.split_once('x').expect("a size, such as 1440x900");
        (wide.parse().unwrap(), high.parse().unwrap())
    });
    for look in looks.split(',') {
        let Some(mut tour) = tour("screen", look, language, size, entries()) else {
            return;
        };
        tour.update(|_, cx| begin(cx));
        tour.wait("online");
        settle(&mut tour, 300);
        for screen in list.iter().skip(part - 1).step_by(of) {
            let address = env::var("OWS_TOUR").unwrap_or_default();
            let link = format!("{address}/{}", screen.route);
            let route = Route::parse(&link, &address).expect("a place of the workspace");
            // What the place before left open, such as a menu or a dialog, is not part of this one.
            tour.update(|window, cx| {
                window.close_all_dialogs(cx);
                window.blur(cx);
            });
            tour.update(|window, cx| open(route, window, cx));
            settle(&mut tour, 700);
            for step in &screen.clicks {
                if let Err(name) = act(&mut tour, step, &screen.name) {
                    println!("{}: no {name} among {:?}", screen.name, tour.names());
                    break;
                }
            }
            if env::var("OWS_NAMES").is_ok() {
                println!("{}: {:?}", screen.name, tour.names());
            }
            tour.shot(&screen.name);
        }
    }
}
