//! The things the person answers for.

use super::*;

#[test]
#[ignore = "needs a workspace to walk through"]
fn duties_light_in_chinese() {
    walk(LIGHT);
}
#[test]
#[ignore = "needs a workspace to walk through"]
fn duties_dark_in_english() {
    walk(DARK);
}
fn walk(look: (&str, Language)) {
    let Some(mut tour) = open("workbench-duties", look) else {
        return;
    };
    let tour = &mut tour;
    tour.click("responsibilities");
    tour.wait("resources");
    tour.wait("admin");
    tour.shot("resources");
    tour.click("duty-filter");
    tour.wait("app projects");
    tour.shot("apps");
    tour.click("app projects");
    // The projects of other walks may stand before it and put it out of sight.
    tour.click("duty-search");
    tour.write("Globex");
    tour.wait("duty Globex renewal · Demo");
    tour.shot("projects");
    tour.click("duty Globex renewal · Demo");
    assert!(led(tour).contains("#/projects/p/"));
    tour.click("duty-search");
    tour.write("zzqxj");
    tour.wait("clear-filters");
    tour.shot("nothing");
    tour.click("clear-filters");
    tour.wait_gone("clear-filters");
    tour.click("admin");
    assert!(led(tour).contains("#/admin"));
    tour.click("resources");
    tour.click("back");
    tour.wait("desk");
    go(tour, "#/workbench?view=management");
    tour.wait("management");
}
