//! A new request out of a template with every kind of field.

use crate::common::*;

#[test]
#[ignore = "needs a workspace that runs"]
fn writes_a_request() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-new", look, language) else {
            return;
        };
        tour.click("new-request");
        tour.wait("find-template");
        settle(&mut tour);
        tour.shot("chooser");
        tour.click("find-template");
        tour.write("event req");
        tour.wait("template Event request");
        tour.shot("found");
        tour.keys("enter");
        tour.wait("paper");
        settle(&mut tour);
        // A draft of an earlier walk is thrown away.
        if tour.sees("discard") {
            tour.click("discard");
            agree(&mut tour);
            tour.wait_gone("discard");
            settle(&mut tour);
        }
        tour.shot("paper");
        // To send it with gaps shows them.
        tour.click("send");
        settle(&mut tour);
        tour.shot("gaps");
        press(&mut tour, "paper", "request-title");
        let title = of_now("Tour: summer meeting");
        tour.write(&title);
        press(&mut tour, "paper", "field Event");
        tour.write("Summer meeting");
        press(&mut tour, "paper", "field Reason");
        tour.write("Everyone meets ");
        tour.keys("cmd-b");
        tour.write("once a year");
        tour.keys("cmd-b enter");
        tour.click("format_list_bulleted field Reason");
        tour.write("in June");
        tour.keys("enter");
        tour.write("by train");
        tour.shot("reason");
        tour.click("fullscreen field Reason");
        settle(&mut tour);
        tour.keys("enter enter");
        tour.click("format_h2 field Reason large");
        tour.write("Afterwards");
        settle(&mut tour);
        tour.shot("reason-large");
        tour.click("fullscreen_exit field Reason large");
        tour.wait_gone("field Reason large");
        settle(&mut tour);
        tour.shot("reason-kept");
        some_day(&mut tour, "field Day");
        press(&mut tour, "paper", "field Start");
        tour.write("9:30");
        press(&mut tour, "paper", "field Budget");
        tour.write("3200.50");
        press(&mut tour, "paper", "field Guests");
        tour.write("40");
        pick(&mut tour, "paper", "field Do people travel?", "Yes");
        settle(&mut tour);
        tour.shot("filled");
        press(&mut tour, "paper", "section-after");
        settle(&mut tour);
        press(&mut tour, "paper", "How they travel: Train");
        press(&mut tour, "paper", "What they need: Hotel");
        press(&mut tour, "paper", "What they need: Taxi");
        settle(&mut tour);
        tour.shot("travel");
        // Going back keeps what was said.
        press(&mut tour, "paper", "section-before");
        settle(&mut tour);
        reach(&mut tour, "paper", "field Event");
        tour.shot("before");
        press(&mut tour, "paper", "section-after");
        settle(&mut tour);
        press(&mut tour, "paper", "section-after");
        press(&mut tour, "paper", "field Host");
        tour.write("grace");
        tour.wait("found Grace Hopper");
        tour.shot("host");
        tour.click("found Grace Hopper");
        press(&mut tour, "paper", "field Department");
        opens(&mut tour, "choose Engineering");
        tour.shot("departments");
        tour.click("choose Engineering");
        settle(&mut tour);
        if tour.sees("confirm") {
            tour.click("confirm");
            tour.wait_gone("confirm");
        }
        press(&mut tour, "paper", "field Offers");
        settle(&mut tour);
        tour.shot("offers");
        tour.keys("escape");
        tour.wait_gone("confirm");
        press(&mut tour, "paper", "cell What 1");
        tour.write("Room");
        press(&mut tour, "paper", "cell Quantity 1");
        tour.write("2");
        press(&mut tour, "paper", "cell Unit price 1");
        tour.write("900");
        press(&mut tour, "paper", "add-row Costs");
        press(&mut tour, "paper", "cell What 2");
        tour.write("Lunch");
        press(&mut tour, "paper", "cell Quantity 2");
        tour.write("40");
        press(&mut tour, "paper", "cell Unit price 2");
        tour.write("18");
        settle(&mut tour);
        tour.shot("rows");
        press(&mut tour, "paper", "add-row Costs");
        press(&mut tour, "paper", "remove-row 3");
        tour.wait_gone("remove-row 3");
        press(&mut tour, "paper", "How sure are you?: 4");
        press(&mut tour, "paper", "How important is it?: 4");
        press(&mut tour, "paper", "Rooms: Morning Large");
        press(&mut tour, "paper", "Rooms: Afternoon Small");
        press(&mut tour, "paper", "Equipment: Morning Screen");
        press(&mut tour, "paper", "Equipment: Morning Sound");
        press(&mut tour, "paper", "field Contact");
        tour.write("venue@example.com");
        press(&mut tour, "paper", "field The venue knows about it");
        settle(&mut tour);
        tour.shot("rest");
        press(&mut tour, "paper", "fold copy-to");
        settle(&mut tour);
        press(&mut tour, "paper", "copy-to");
        let name = ows_shell::testing::colleague(&mut tour);
        tour.write(&name);
        tour.wait(&format!("found {name}"));
        tour.click(&format!("found {name}"));
        settle(&mut tour);
        tour.shot("end");
        tour.click("send");
        tour.wait(&format!("request {title}"));
        tour.wait("facts");
        settle(&mut tour);
        tour.shot("sent");
    }
}
