//! A walk that is written down in a file, for pictures beside the page's: `OWS_TOUR_STEPS` names it. Each step is an
//! array of what is done and with what.

use ows_ui::Language;
use serde_json::Value;
use std::time::Duration;

#[test]
#[ignore = "needs a workspace that runs"]
fn steps() {
    let Ok(file) = std::env::var("OWS_TOUR_STEPS") else {
        return;
    };
    let walks: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    for walk in walks.as_array().unwrap() {
        let look = walk["look"].as_str().unwrap_or("slack:light").to_owned();
        let language = match walk["language"].as_str() {
            Some("zh") => Language::Chinese,
            _ => Language::English,
        };
        let name = walk["name"].as_str().unwrap_or("steps");
        let Some(mut tour) = crate::support::start(name, &look, language) else {
            return;
        };
        for step in walk["steps"].as_array().unwrap() {
            let text = |at: usize| step[at].as_str().unwrap_or_default().to_owned();
            let number = |at: usize| step[at].as_f64().unwrap_or_default() as f32;
            match text(0).as_str() {
                "go" => {
                    let route = ows_ui::Route::parse(&format!("#/{}", text(1)), "").unwrap();
                    tour.update(|window, cx| ows_ui::open(route, window, cx));
                    tour.pass(Duration::from_millis(900));
                }
                "wait" => drop(tour.wait(&text(1))),
                "gone" => tour.wait_gone(&text(1)),
                "click" => tour.click(&text(1)),
                "hover" => tour.hover(&text(1)),
                "bring" => tour.bring(&text(1)),
                "scroll" => tour.scroll(&text(1), number(2)),
                "write" => tour.write(&text(1)),
                "keys" => tour.keys(&text(1)),
                "pass" => tour.pass(Duration::from_millis(number(1) as u64)),
                "size" => tour.resize(number(1), number(2)),
                "names" => eprintln!("{} {:?}", text(1), tour.names()),
                "shot" => tour.shot(&text(1)),
                other => panic!("no step {other}"),
            }
        }
    }
}
