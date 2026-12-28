//! Contacts on paper: the chosen ones, one alone, or the whole list, in the columns the table has. The system's print
//! dialog prints web content, so the list is written as a text for `ows_web`, and shown before it is printed.

use crate::{Contacts, facts, known::Contact, table::Column};
use gpui::{Context, Window, div, prelude::*, px};
use gpui_component::button::Button;
use ows_ui::{Named, Paints, Words, parts::Ask, parts::icon_button};
use ows_web::{Pictures, WebText};

/// How the list looks on paper: the names of the columns are on every sheet, and nobody is cut in two.
const STYLE: &str = "h1{font-size:20px;font-weight:600;margin:0 0 12px}\
    table{border-collapse:collapse;width:100%;font-size:13px}\
    th,td{text-align:start;vertical-align:top;padding:6px 16px 6px 0;border-bottom:1px solid #dadce0}\
    th{color:#5f6368;font-weight:500;overflow-wrap:break-word}\
    td:first-child{font-weight:500}\
    tr{break-inside:avoid}\
    .letter td{border:0;color:#5f6368;font-size:12px;padding-top:12px;break-after:avoid}\
    @media print{table{font-size:12px}th,td{padding-right:10px}}";

/// Words as they stand in the text: nothing a person wrote is taken for a part of the page.
fn plain(words: &str) -> String {
    let words = words.replace('&', "&amp;").replace('<', "&lt;");
    words.replace('>', "&gt;").replace('"', "&quot;")
}
/// A list with its title, the names of its columns, and for each person their name and what stands in the columns. A
/// letter stands over those who begin with it, as in the table.
fn sheet(title: &str, columns: &[String], people: &[(String, Vec<String>)]) -> String {
    let line = |cells: &mut dyn Iterator<Item = &String>, kind: &str| {
        let cells = cells.map(|cell| format!("<{kind}>{}</{kind}>", plain(cell)));
        format!("<tr>{}</tr>", cells.collect::<String>())
    };
    let mut before = None;
    let mut rows = String::new();
    for (name, cells) in people {
        let letter = facts::initial(name);
        if letter.is_some() && letter != before {
            let letter = plain(letter.as_deref().unwrap_or_default());
            let wide = columns.len();
            rows += &format!("<tr class=letter><td colspan={wide}>{letter}</td></tr>");
        }
        before = letter;
        rows += &line(&mut std::iter::once(name).chain(cells), "td");
    }
    format!(
        "<style>{STYLE}</style><h1>{}</h1><table><thead>{}</thead><tbody>{rows}</tbody></table>",
        plain(title),
        line(&mut columns.iter(), "th"),
    )
}

impl Contacts {
    /// What a column of the table says of a contact.
    pub(crate) fn told(&self, column: Column, contact: &Contact) -> String {
        match column {
            Column::Email => contact.emails.first().cloned().unwrap_or_default(),
            Column::Phone => {
                let phone = contact.phones.first();
                phone.map(|phone| phone.value.clone()).unwrap_or_default()
            }
            Column::Work => {
                let work = [contact.title.as_deref(), contact.company.as_deref()];
                let work = work.into_iter().flatten().filter(|part| !part.is_empty());
                work.collect::<Vec<_>>().join(", ")
            }
            Column::Labels => self.label_names(contact.label_ids.as_ref()),
        }
    }

    pub(crate) fn draw_print(&self, cx: &mut Context<Self>) -> Option<Button> {
        let any = self.place.is_book() && !self.people().is_empty();
        any.then(|| {
            icon_button("print-list", "print", cx.text("contacts.print"))
                .on_click(cx.listener(|this, _, window, cx| this.print_list(window, cx)))
                .named("print-list")
        })
    }
    /// The chosen contacts, or all of the list, also those that were not read yet.
    fn print_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.chosen.is_empty() {
            return self.print(self.chosen_people(), window, cx);
        }
        self.read_all(window, cx, |this, window, cx| {
            this.print(this.people().to_vec(), window, cx);
        });
    }

    /// Shows how the contacts will look on paper, and gives them to the system's print dialog.
    pub(crate) fn print(&self, people: Vec<Contact>, window: &mut Window, cx: &mut Context<Self>) {
        let columns = std::iter::once("contacts.person")
            .chain(self.looks.columns.iter().map(|column| column.text()))
            .map(|text| cx.text(text).to_string())
            .collect::<Vec<_>>();
        let lines = people.iter().map(|one| {
            let cells = self.looks.columns.iter();
            let cells = cells.map(|column| self.told(*column, one)).collect();
            (one.name.full.clone(), cells)
        });
        let title = match self.place.is_book() {
            true => self.title(cx).0,
            false => cx.text("contacts.title"),
        };
        let html = sheet(&title, &columns, &lines.collect::<Vec<_>>());
        // It has no links, and shows no pictures: there is nothing to follow or to fetch.
        let paper = cx.new(|cx| WebText::new(html, Pictures::Blocked, |_, _, _| {}, window, cx));
        let (printed, ready) = (paper.clone(), paper.clone());
        let most = ows_ui::frame::inner(window).size;
        let high = (most.height - px(260.)).max(px(200.)).min(px(620.));
        Ask::new(cx.text("contacts.print"), cx.text("contacts.print"))
            .icon("print")
            // Without it there is nothing the system could print.
            .ready(move |cx| ready.read(cx).is_shown())
            .width((f32::from(most.width) * 0.9).min(820.))
            .open(
                move |_, cx| {
                    div()
                        .w_full()
                        .h(high)
                        .rounded(px(8.))
                        .overflow_hidden()
                        .border_1()
                        .border_color(cx.paint().outline_variant)
                        .child(paper.clone())
                        .named("paper")
                        .into_any_element()
                },
                move |window, cx| {
                    printed.update(cx, |paper, _| paper.print(window));
                    // The system prints from what is shown here, so it stays until the person closes it.
                    false
                },
                window,
                cx,
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_on_paper_has_its_letters_and_columns_and_no_markup_of_anybody() {
        let columns = ["Name", "Email"].map(str::to_owned);
        let people = [
            ("Ada", "ada@example.com"),
            ("Amir <b>", "a&b@example.com"),
            ("Bo", ""),
        ];
        let people = people.map(|(name, email)| (name.to_owned(), vec![email.to_owned()]));
        let html = sheet("Friends & family", &columns, &people);
        assert!(html.contains("<h1>Friends &amp; family</h1>"));
        assert!(html.contains("<thead><tr><th>Name</th><th>Email</th></tr></thead>"));
        assert!(html.contains("<tr><td>Amir &lt;b&gt;</td><td>a&amp;b@example.com</td></tr>"));
        assert_eq!(html.matches("class=letter").count(), 2);
        assert!(html.find("<td>Ada</td>") < html.find("<td>Bo</td>"));
    }
}
