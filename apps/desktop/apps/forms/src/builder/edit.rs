//! The form as it is being changed, without a window: what goes where, what a change of a question's kind keeps, and
//! what a field of a card reads and writes. The page's rules are in `modules/forms/client/FormBuilder.tsx`.

use crate::{
    model::{
        Attachment, Block, Cell, Choice, Column, Definition, Line, Question, Quiz, Section, Sort,
        Target, Theme, Validation,
    },
    said,
};
use serde_json::{Value, json};
use std::{
    collections::hash_map::RandomState,
    hash::{BuildHasher, Hasher},
};

/// The currency of amounts that name none.
pub const CURRENCY: &str = "USD";
/// The kinds of a question in the menu, and those that begin a group of it.
pub const KINDS: [(Sort, bool); 19] = [
    (Sort::ShortAnswer, false),
    (Sort::Paragraph, false),
    (Sort::MultipleChoice, true),
    (Sort::Checkboxes, false),
    (Sort::Dropdown, false),
    (Sort::FileUpload, true),
    (Sort::LinearScale, true),
    (Sort::Rating, false),
    (Sort::MultipleChoiceGrid, false),
    (Sort::CheckboxGrid, false),
    (Sort::Date, true),
    (Sort::Time, false),
    (Sort::Person, true),
    (Sort::Department, false),
    (Sort::Number, false),
    (Sort::Currency, false),
    (Sort::Email, false),
    (Sort::Phone, false),
    (Sort::LineItems, false),
];
/// Kinds of files that an answer may be limited to, with the endings of each.
pub const UPLOADS: [(&str, &[&str]); 8] = [
    ("document", &["doc", "docx", "odt", "rtf", "txt", "md"]),
    ("presentation", &["ppt", "pptx", "odp", "key"]),
    ("spreadsheet", &["xls", "xlsx", "ods", "csv", "tsv"]),
    ("drawing", &["svg", "drawio", "ai", "eps", "psd"]),
    ("pdf", &["pdf"]),
    (
        "image",
        &[
            "png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "tif", "tiff",
        ],
    ),
    ("video", &["mp4", "mov", "webm", "avi", "mkv", "m4v"]),
    ("audio", &["mp3", "wav", "m4a", "ogg", "flac", "aac"]),
];

/// The name of a kind, and its icon, in the menu of kinds.
pub fn look(sort: &Sort) -> (&'static str, &'static str) {
    match sort {
        Sort::ShortAnswer => ("shortAnswer", "format_align_left"),
        Sort::Paragraph => ("paragraph", "format_align_justify"),
        Sort::MultipleChoice => ("multipleChoice", "target"),
        Sort::Checkboxes => ("checkboxes", "check_box"),
        Sort::Dropdown => ("dropdown", "arrow_drop_down_circle"),
        Sort::FileUpload => ("fileUpload", "cloud_upload"),
        Sort::LinearScale => ("linearScale", "more_horiz"),
        Sort::Rating => ("rating", "star"),
        Sort::MultipleChoiceGrid => ("multipleChoiceGrid", "apps"),
        Sort::CheckboxGrid => ("checkboxGrid", "grid_on"),
        Sort::Date => ("date", "calendar_month"),
        Sort::Time => ("time", "schedule"),
        Sort::Person => ("person", "group"),
        Sort::Department => ("department", "corporate_fare"),
        Sort::Number => ("number", "123"),
        Sort::Currency => ("currency", "attach_money"),
        Sort::Email => ("email", "mail"),
        Sort::Phone => ("phone", "call"),
        Sort::LineItems => ("lineItems", "table"),
        // One of a newer server is shown as what it can at least be read as.
        Sort::Other(_) => ("shortAnswer", "format_align_left"),
    }
}
pub fn chooses(sort: &Sort) -> bool {
    matches!(
        sort,
        Sort::MultipleChoice | Sort::Checkboxes | Sort::Dropdown
    )
}
/// Whether an answer can lead to another section.
pub fn branches(sort: &Sort) -> bool {
    matches!(sort, Sort::MultipleChoice | Sort::Dropdown)
}
/// Whether there are rules for its answers that the author sets.
pub fn has_rules(sort: &Sort) -> bool {
    matches!(
        sort,
        Sort::ShortAnswer
            | Sort::Paragraph
            | Sort::Number
            | Sort::Currency
            | Sort::Checkboxes
            | Sort::LineItems
            | Sort::Email
            | Sort::Phone
    )
}
/// The kinds that a question can be turned into. A column of a smart table keeps its type, so that a question about
/// one is only shown in another way.
pub fn kinds_for(question: &Question) -> Vec<(Sort, bool)> {
    if question.linked_field != Some(true) {
        return KINDS.to_vec();
    }
    let kinds: Vec<Sort> = match question.sort {
        Sort::MultipleChoice | Sort::Dropdown => vec![Sort::MultipleChoice, Sort::Dropdown],
        Sort::ShortAnswer | Sort::Paragraph => vec![Sort::ShortAnswer, Sort::Paragraph],
        ref own => vec![own.clone()],
    };
    kinds.into_iter().map(|kind| (kind, false)).collect()
}

/// A new id, as `q-x3f9a1`.
pub fn new_id(prefix: &str) -> String {
    let mut number = RandomState::new().build_hasher().finish();
    let mut letters = String::new();
    for _ in 0..6 {
        let digit = (number % 36) as u32;
        letters.extend(char::from_digit(digit, 36));
        number /= 36;
    }
    format!("{prefix}-{letters}")
}

/// A number as a person writes it.
pub fn number(value: f64) -> String {
    if value.fract() == 0. && value.abs() < 1e15 {
        format!("{value:.0}")
    } else {
        value.to_string()
    }
}

/// A limit that an answer has to keep.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rule {
    MinLength,
    MaxLength,
    Pattern,
    Message,
    Min,
    Max,
    MinSelected,
    MaxSelected,
    MinRows,
    MaxRows,
}
/// What is written in a field of the builder. The first name is the id of a question, a section or a block, and the
/// second that of a choice, a row or a column in it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    FormTitle,
    FormText,
    Title(String),
    Text(String),
    Choice(String, String),
    Row(String, String),
    Column(String, String),
    ScaleMin(String),
    ScaleMax(String),
    Low(String),
    High(String),
    Currency(String),
    LineCurrency(String),
    Rule(String, Rule),
    Points(String),
    Key(String),
    Praise(String),
    Blame(String),
}
impl Spot {
    /// The card it is in. None is the head of the form.
    pub fn card(&self) -> Option<&str> {
        match self {
            Self::FormTitle | Self::FormText => None,
            Self::Title(id)
            | Self::Text(id)
            | Self::Choice(id, _)
            | Self::Row(id, _)
            | Self::Column(id, _)
            | Self::ScaleMin(id)
            | Self::ScaleMax(id)
            | Self::Low(id)
            | Self::High(id)
            | Self::Currency(id)
            | Self::LineCurrency(id)
            | Self::Rule(id, _)
            | Self::Points(id)
            | Self::Key(id)
            | Self::Praise(id)
            | Self::Blame(id) => Some(id),
        }
    }
    /// Whether only a number goes there.
    pub fn counts(&self) -> bool {
        match self {
            Self::ScaleMin(_) | Self::ScaleMax(_) | Self::Points(_) => true,
            Self::Rule(_, rule) => !matches!(rule, Rule::Pattern | Rule::Message),
            _ => false,
        }
    }
}

/// What stands in a section: a question, or what was put between two.
#[derive(Clone, Debug, PartialEq)]
pub enum Card {
    Question(Box<Question>),
    Block(Box<Block>),
}
impl Card {
    pub fn id(&self) -> &str {
        match self {
            Self::Question(one) => &one.id,
            Self::Block(one) => &one.id,
        }
    }
}

/// A text for something new, by its id in the catalog and the number in it.
pub type Says<'a> = &'a dyn Fn(&str, usize) -> String;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub title: String,
    pub description: String,
    pub theme: Theme,
    /// In their order.
    pub sections: Vec<Section>,
    /// In their order, section by section.
    pub questions: Vec<Question>,
}

impl Draft {
    pub fn of(form: &Definition) -> Self {
        let mut sections = form.sections.clone();
        sections.sort_by(|a, b| a.order.total_cmp(&b.order));
        let mut draft = Self {
            title: form.title.clone(),
            description: form.description.clone(),
            theme: form.theme.clone(),
            sections,
            questions: form.questions.clone(),
        };
        draft.settle();
        draft
    }
    /// Puts the questions into the order of their sections, and counts them.
    fn settle(&mut self) {
        let mut all = std::mem::take(&mut self.questions);
        for (order, section) in self.sections.iter_mut().enumerate() {
            section.order = order as f64;
            let (own, others) = all
                .into_iter()
                .partition(|one| one.section_id == section.id);
            self.questions.extend::<Vec<_>>(own);
            all = others;
        }
        // The server refuses a question of no section, and says so.
        self.questions.extend(all);
        for (order, question) in self.questions.iter_mut().enumerate() {
            question.order = order as f64;
        }
    }

    /// What the server is sent. A form without a name keeps the one it has there, and its look.
    pub fn sent(&self, form: &Definition) -> Value {
        let mut draft = self.clone();
        draft.settle();
        if draft.title.trim().is_empty() {
            draft.title = form.title.clone();
            let kept = form.theme.header.as_ref();
            let kept = kept.and_then(|header| header.title_format.clone());
            if let Some(header) = &mut draft.theme.header {
                header.title_format = kept;
            }
        }
        json!({
            "id": form.id,
            "expectedVersion": form.version,
            "title": draft.title,
            "description": draft.description,
            "theme": draft.theme,
            "sections": draft.sections,
            "questions": draft.questions,
        })
    }

    // ------------------------------------------------------------------------------------------------ places

    pub fn section_at(&self, id: &str) -> Option<usize> {
        self.sections.iter().position(|section| section.id == id)
    }
    pub fn section(&self, id: &str) -> Option<&Section> {
        self.sections.iter().find(|section| section.id == id)
    }
    pub fn section_mut(&mut self, id: &str) -> Option<&mut Section> {
        self.sections.iter_mut().find(|section| section.id == id)
    }
    pub fn question(&self, id: &str) -> Option<&Question> {
        self.questions.iter().find(|question| question.id == id)
    }
    pub fn question_mut(&mut self, id: &str) -> Option<&mut Question> {
        self.questions.iter_mut().find(|question| question.id == id)
    }
    pub fn block(&self, id: &str) -> Option<&Block> {
        let blocks = self.sections.iter().flat_map(|one| &one.layout_blocks);
        blocks.flatten().find(|block| block.id == id)
    }
    pub fn block_mut(&mut self, id: &str) -> Option<&mut Block> {
        let blocks = self.sections.iter_mut();
        let blocks = blocks.flat_map(|one| &mut one.layout_blocks);
        blocks.flatten().find(|block| block.id == id)
    }

    /// What stands in a section, in its order.
    pub fn cards(&self, section: usize) -> Vec<Card> {
        let Some(section) = self.sections.get(section) else {
            return vec![];
        };
        let own = self.questions.iter();
        let own: Vec<_> = own.filter(|one| one.section_id == section.id).collect();
        said::items(&own, section.layout_blocks.as_deref())
            .into_iter()
            .map(|item| match item {
                said::Item::Question(one) => Card::Question(Box::new(one.clone())),
                said::Item::Block(one) => Card::Block(Box::new(one.clone())),
            })
            .collect()
    }
    fn lists(&self) -> Vec<Vec<Card>> {
        (0..self.sections.len()).map(|at| self.cards(at)).collect()
    }
    /// The questions count through the whole form, and what is between them within its own section.
    fn arrange(&mut self, lists: Vec<Vec<Card>>) {
        self.questions.clear();
        for (section, cards) in self.sections.iter_mut().zip(lists) {
            let mut blocks = vec![];
            for (order, card) in cards.into_iter().enumerate() {
                match card {
                    Card::Block(mut block) => {
                        block.order = order as f64;
                        blocks.push(*block);
                    }
                    Card::Question(question) => {
                        let mut question = put(*question, &section.id, None);
                        question.order = self.questions.len() as f64;
                        self.questions.push(question);
                    }
                }
            }
            if !blocks.is_empty() || section.layout_blocks.is_some() {
                section.layout_blocks = Some(blocks);
            }
        }
    }
    /// The ids of what stands in a section, in its order.
    pub fn ids(&self, section: usize) -> Vec<&str> {
        let Some(section) = self.sections.get(section) else {
            return vec![];
        };
        let own = self.questions.iter();
        let own: Vec<_> = own.filter(|one| one.section_id == section.id).collect();
        let items = said::items(&own, section.layout_blocks.as_deref()).into_iter();
        items
            .map(|item| match item {
                said::Item::Question(one) => one.id.as_str(),
                said::Item::Block(one) => one.id.as_str(),
            })
            .collect()
    }
    /// The section a card is in, and its place there.
    pub fn place(&self, id: &str) -> Option<(usize, usize)> {
        (0..self.sections.len()).find_map(|section| {
            let at = self.ids(section).iter().position(|one| *one == id)?;
            Some((section, at))
        })
    }
    /// Puts back what this has and `now` has not, where it stood. Everything else stays as it is there.
    pub fn give_back(&self, now: &mut Self) {
        let is_new = |id: &str| now.section(id).is_none();
        let gone: Vec<_> = self.sections.iter().filter(|one| is_new(&one.id)).collect();
        for section in &gone {
            let mut back = (*section).clone();
            back.layout_blocks = None;
            let at = self.section_at(&section.id).unwrap_or_default();
            now.sections.insert(at.min(now.sections.len()), back);
        }
        let returns = |to: Option<&Target>| {
            let to = to.and_then(|to| to.section_id.as_deref());
            to.is_some_and(|to| gone.iter().any(|one| one.id == to))
        };
        for (at, section) in self.sections.iter().enumerate() {
            let Some(to) = now.section_at(&section.id) else {
                continue;
            };
            let came_back = gone.iter().any(|one| one.id == section.id);
            for (slot, card) in self.cards(at).into_iter().enumerate() {
                match now.place(card.id()) {
                    Some(from) if came_back => {
                        now.take(from, (to, slot));
                    }
                    Some(_) => {}
                    None => {
                        let mut lists = now.lists();
                        let end = lists[to].len();
                        lists[to].insert(slot.min(end), card);
                        now.arrange(lists);
                    }
                }
            }
            if returns(Some(&section.next_action)) {
                now.sections[to].next_action = section.next_action.clone();
            }
        }
        for question in &self.questions {
            for option in question.options.iter().flatten() {
                if returns(option.branch.as_ref())
                    && let Some(now) = now.question_mut(&question.id)
                    && let Some(now) = option_mut(now, &option.id)
                {
                    now.branch = option.branch.clone();
                }
            }
        }
    }
    /// Takes a card to another place. Places are counted before it is taken out. Says whether anything changed.
    pub fn take(&mut self, from: (usize, usize), to: (usize, usize)) -> bool {
        if from.0 == to.0 && (to.1 == from.1 || to.1 == from.1 + 1) {
            return false;
        }
        let mut lists = self.lists();
        if to.0 >= lists.len() || from.1 >= lists.get(from.0).map_or(0, Vec::len) {
            return false;
        }
        let card = lists[from.0].remove(from.1);
        let at = to.1 - usize::from(from.0 == to.0 && from.1 < to.1);
        let end = lists[to.0].len();
        lists[to.0].insert(at.min(end), card);
        self.arrange(lists);
        true
    }
    /// Where a card goes with a step up or down. A step over the edge of a section leads into the next.
    pub fn next(&self, id: &str, down: bool) -> Option<(usize, usize)> {
        let (section, at) = self.place(id)?;
        let end = |section: usize| self.cards(section).len();
        match down {
            false if at > 0 => Some((section, at - 1)),
            false => Some((section.checked_sub(1)?, end(section - 1))),
            true if at + 1 < end(section) => Some((section, at + 2)),
            true => (section + 1 < self.sections.len()).then_some((section + 1, 0)),
        }
    }
    pub fn step(&mut self, id: &str, down: bool) -> bool {
        let Some((from, to)) = self.place(id).zip(self.next(id, down)) else {
            return false;
        };
        self.take(from, to)
    }
    /// Puts cards behind another one of the section, or at its end.
    pub fn insert(&mut self, section: usize, after: Option<&str>, added: Vec<Card>) {
        let mut lists = self.lists();
        let Some(cards) = lists.get_mut(section) else {
            return;
        };
        let at = cards.iter().position(|card| Some(card.id()) == after);
        let at = at.map_or(cards.len(), |at| at + 1);
        cards.splice(at..at, added);
        self.arrange(lists);
    }
    pub fn remove(&mut self, id: &str) {
        let mut lists = self.lists();
        for cards in &mut lists {
            cards.retain(|card| card.id() != id);
        }
        self.arrange(lists);
    }
    /// A copy right behind the question. It is no column of a table yet.
    pub fn duplicate(&mut self, id: &str) -> Option<String> {
        let (section, _) = self.place(id)?;
        let mut copy = in_currency(self.question(id)?.clone());
        copy.id = new_id("q");
        copy.base_field_id = None;
        copy.linked_field = None;
        let new = copy.id.clone();
        self.insert(section, Some(id), vec![Card::Question(Box::new(copy))]);
        Some(new)
    }
    /// Adds a section at the end. What was the last one leads there, unless it leads elsewhere.
    pub fn add_section(&mut self, title: String) -> String {
        if let Some(last) = self.sections.last_mut()
            && last.next_action.kind == "submit"
        {
            last.next_action = target("continue");
        }
        let section = Section {
            id: new_id("sec"),
            title,
            order: self.sections.len() as f64,
            next_action: target("submit"),
            description: Some(String::new()),
            ..Section::default()
        };
        let id = section.id.clone();
        self.sections.push(section);
        id
    }
    /// Removes a section and keeps what is in it: it goes to the first of the others, whose id is the answer.
    pub fn remove_section(&mut self, id: &str) -> Option<String> {
        let other = self.sections.iter().find(|one| one.id != id)?.id.clone();
        let gone = self.section_at(id)?;
        let is_first = gone == 0;
        let moved = self.cards(gone);
        let gone = self.sections.remove(gone);
        for question in &mut self.questions {
            let to = match question.section_id == gone.id {
                true => other.clone(),
                false => question.section_id.clone(),
            };
            *question = put(std::mem::take(question), &to, Some(&gone.id));
        }
        for section in &mut self.sections {
            if section.next_action.section_id.as_deref() == Some(id) {
                section.next_action = target("continue");
            }
        }
        // They keep their order: before what is in the other section where they were above it, and behind it otherwise.
        let at = self.section_at(&other)?;
        let mut lists = self.lists();
        let is_moved = |card: &Card| moved.iter().any(|one| one.id() == card.id());
        lists[at].retain(|card| !is_moved(card));
        let moved = moved.into_iter().map(|card| match card {
            Card::Question(one) => Card::Question(Box::new(put(*one, &other, Some(&gone.id)))),
            block => block,
        });
        let end = if is_first { 0 } else { lists[at].len() };
        lists[at].splice(end..end, moved);
        self.arrange(lists);
        Some(other)
    }

    // ------------------------------------------------------------------------------------------------ kinds

    /// Turns a question into another kind. Its title, its picture and its files stay, and so do its choices where the
    /// new kind has some.
    pub fn turn(&mut self, id: &str, into: Sort, currency: &str, says: Says) {
        let Some(question) = self.question_mut(id) else {
            return;
        };
        question.sort = into.clone();
        question.validation = None;
        if let Some(quiz) = &question.quiz {
            question.quiz = Some(Quiz {
                points: quiz.points,
                manual_grading: Some(true),
                ..Quiz::default()
            });
        }
        if !chooses(&into) {
            question.options = None;
            question.allow_other = None;
            question.shuffle_options = None;
        } else if question.options.as_ref().is_none_or(Vec::is_empty) {
            let new = |at| choice(says("forms.builder.optionDefault", at));
            question.options = Some(vec![new(1), new(2)]);
        }
        if into == Sort::Checkboxes {
            for option in question.options.iter_mut().flatten() {
                option.branch = None;
            }
        }
        let cell = |prefix: &str, text: &str, at| Cell {
            id: new_id(prefix),
            label: says(text, at),
            ..Cell::default()
        };
        match into {
            Sort::LinearScale if question.scale_min.is_none() => {
                question.scale_min = Some(1);
                question.scale_max = Some(5);
            }
            Sort::Rating if question.rating_max.is_none() => {
                question.rating_max = Some(5);
                question.rating_icon = Some("star".into());
            }
            Sort::MultipleChoiceGrid | Sort::CheckboxGrid
                if question.grid_rows.as_ref().is_none_or(Vec::is_empty) =>
            {
                question.grid_rows = Some(vec![cell("row", "forms.builder.gridRowDefault", 1)]);
                let column = |at| cell("col", "forms.builder.gridColDefault", at);
                question.grid_columns = Some(vec![column(1), column(2)]);
            }
            Sort::Currency if question.currency_code.is_none() => {
                question.currency_code = Some(currency.to_owned());
            }
            Sort::FileUpload => {
                question.validation = Some(Validation {
                    max_files: Some(1),
                    max_file_size_mb: Some(10.),
                    ..Validation::default()
                });
            }
            Sort::LineItems
                if question
                    .line_item_columns
                    .as_ref()
                    .is_none_or(Vec::is_empty) =>
            {
                question.line_item_currency = Some(currency.to_owned());
                question.line_item_columns = Some(line_columns(says));
            }
            _ => {}
        }
        if into != Sort::Date {
            question.include_time = None;
            question.include_year = None;
        }
    }

    // ------------------------------------------------------------------------------------------------ fields

    /// The files with a card, or with the head of the form.
    pub fn files(&self, card: Option<&str>) -> Option<&[Attachment]> {
        let Some(id) = card else {
            let header = self.theme.header.as_ref()?;
            return header.attachments.as_deref();
        };
        if let Some(one) = self.question(id) {
            return one.attachments.as_deref();
        }
        if let Some(one) = self.section(id) {
            return one.attachments.as_deref();
        }
        self.block(id)?.attachments.as_deref()
    }
    pub fn set_files(&mut self, card: Option<&str>, files: Vec<Attachment>) {
        let Some(id) = card else {
            self.theme.header.get_or_insert_default().attachments = Some(files);
            return;
        };
        if let Some(one) = self.question_mut(id) {
            one.attachments = Some(files);
        } else if let Some(one) = self.section_mut(id) {
            one.attachments = Some(files);
        } else if let Some(one) = self.block_mut(id) {
            one.attachments = Some(files);
        }
    }
    /// Puts more choices, rows or columns behind one of them, as when several lines are pasted.
    pub fn add_lines(&mut self, spot: &Spot, lines: &[String]) {
        let Some(question) = spot.card().map(str::to_owned) else {
            return;
        };
        let Some(question) = self.question_mut(&question) else {
            return;
        };
        let cells = |cells: &mut Vec<Cell>, id: &String, prefix: &str| {
            let at = cells.iter().position(|one| one.id == *id);
            let at = at.map_or(cells.len(), |at| at + 1);
            let added = lines.iter().map(|line| Cell {
                id: new_id(prefix),
                label: line.clone(),
                ..Cell::default()
            });
            cells.splice(at..at, added);
        };
        match spot {
            Spot::Choice(_, id) => {
                let options = question.options.get_or_insert_default();
                let at = options.iter().position(|one| one.id == *id);
                let at = at.map_or(options.len(), |at| at + 1);
                let added = lines.iter().map(|line| choice(line.clone()));
                options.splice(at..at, added);
            }
            Spot::Row(_, id) => cells(cells_mut(question, true), id, "row"),
            Spot::Column(_, id) => cells(cells_mut(question, false), id, "col"),
            _ => {}
        }
    }

    /// A text with its looks, as [`Spot::Title`] and [`Spot::Text`] of the form, a section, a question or a block.
    pub fn written(&self, spot: &Spot) -> (String, Option<Vec<Line>>) {
        let header = self.theme.header.as_ref();
        let text = |text: &Option<String>| text.clone().unwrap_or_default();
        match spot {
            Spot::FormTitle => (
                self.title.clone(),
                header.and_then(|header| header.title_format.clone()),
            ),
            Spot::FormText => (
                self.description.clone(),
                header.and_then(|header| header.description_format.clone()),
            ),
            Spot::Title(id) => {
                if let Some(one) = self.question(id) {
                    (one.title.clone(), one.title_format.clone())
                } else if let Some(one) = self.section(id) {
                    (one.title.clone(), one.title_format.clone())
                } else if let Some(one) = self.block(id) {
                    (text(&one.title), one.title_format.clone())
                } else {
                    Default::default()
                }
            }
            Spot::Text(id) => {
                if let Some(one) = self.question(id) {
                    (text(&one.description), one.description_format.clone())
                } else if let Some(one) = self.section(id) {
                    (text(&one.description), one.description_format.clone())
                } else if let Some(one) = self.block(id) {
                    (text(&one.description), one.description_format.clone())
                } else {
                    Default::default()
                }
            }
            _ => Default::default(),
        }
    }
    pub fn rewrite(&mut self, spot: &Spot, words: String, format: Option<Vec<Line>>) {
        match spot {
            Spot::FormTitle | Spot::FormText => {
                let is_title = *spot == Spot::FormTitle;
                if format.is_some() || self.theme.header.is_some() {
                    let header = self.theme.header.get_or_insert_default();
                    match is_title {
                        true => header.title_format = format,
                        false => header.description_format = format,
                    }
                }
                match is_title {
                    true => self.title = words,
                    false => self.description = words,
                }
            }
            Spot::Title(id) => {
                if let Some(one) = self.question_mut(id) {
                    (one.title, one.title_format) = (words, format);
                } else if let Some(one) = self.section_mut(id) {
                    (one.title, one.title_format) = (words, format);
                } else if let Some(one) = self.block_mut(id) {
                    (one.title, one.title_format) = (Some(words), format);
                }
            }
            Spot::Text(id) => {
                if let Some(one) = self.question_mut(id) {
                    (one.description, one.description_format) = (Some(words), format);
                } else if let Some(one) = self.section_mut(id) {
                    (one.description, one.description_format) = (Some(words), format);
                } else if let Some(one) = self.block_mut(id) {
                    (one.description, one.description_format) = (Some(words), format);
                }
            }
            _ => {}
        }
    }

    /// What a plain field shows.
    pub fn read(&self, spot: &Spot) -> String {
        let Some(question) = spot.card().and_then(|id| self.question(id)) else {
            return String::new();
        };
        let text = |text: &Option<String>| text.clone().unwrap_or_default();
        let label = |cells: &Option<Vec<Cell>>, id: &String| {
            let mut cells = cells.iter().flatten();
            cells
                .find(|cell| cell.id == *id)
                .map(|cell| cell.label.clone())
                .unwrap_or_default()
        };
        let quiz = question.quiz.as_ref();
        match spot {
            Spot::Choice(_, id) => {
                let mut options = question.options.iter().flatten();
                let option = options.find(|option| option.id == *id);
                option
                    .map(|option| option.label.clone())
                    .unwrap_or_default()
            }
            Spot::Row(_, id) => label(&question.grid_rows, id),
            Spot::Column(_, id) => label(&question.grid_columns, id),
            Spot::ScaleMin(_) => question.scale_min.unwrap_or(1).to_string(),
            Spot::ScaleMax(_) => question.scale_max.unwrap_or(5).to_string(),
            Spot::Low(_) => text(&question.scale_min_label),
            Spot::High(_) => text(&question.scale_max_label),
            Spot::Currency(_) => question.currency_code.clone().unwrap_or(CURRENCY.into()),
            Spot::LineCurrency(_) => question
                .line_item_currency
                .clone()
                .unwrap_or(CURRENCY.into()),
            Spot::Rule(_, rule) => question
                .validation
                .as_ref()
                .map(|rules| read_rule(rules, *rule))
                .unwrap_or_default(),
            Spot::Points(_) => number(quiz.map_or(0., |quiz| quiz.points)),
            Spot::Key(_) => quiz
                .and_then(|quiz| quiz.correct_answers.as_ref())
                .map(key)
                .unwrap_or_default(),
            Spot::Praise(_) => quiz
                .map(|quiz| text(&quiz.correct_feedback))
                .unwrap_or_default(),
            Spot::Blame(_) => quiz
                .map(|quiz| text(&quiz.incorrect_feedback))
                .unwrap_or_default(),
            _ => String::new(),
        }
    }
    /// Writes what was typed into a plain field. Something that is no number changes nothing.
    pub fn write(&mut self, spot: &Spot, typed: &str) {
        let Some(id) = spot.card().map(str::to_owned) else {
            return;
        };
        let Some(question) = self.question_mut(&id) else {
            return;
        };
        let text = || Some(typed.to_owned()).filter(|text| !text.is_empty());
        let relabel = |cells: &mut Option<Vec<Cell>>, id: &String| {
            let mut cells = cells.iter_mut().flatten();
            if let Some(cell) = cells.find(|cell| cell.id == *id) {
                cell.label = typed.to_owned();
            }
        };
        match spot {
            Spot::Choice(_, id) => {
                let mut options = question.options.iter_mut().flatten();
                if let Some(option) = options.find(|option| option.id == *id) {
                    option.label = typed.to_owned();
                }
            }
            Spot::Row(_, id) => relabel(&mut question.grid_rows, id),
            Spot::Column(_, id) => relabel(&mut question.grid_columns, id),
            Spot::ScaleMin(_) => {
                if let Ok(at) = typed.parse::<i32>() {
                    question.scale_min = Some(at.clamp(0, 1));
                }
            }
            Spot::ScaleMax(_) => {
                if let Ok(at) = typed.parse::<i32>() {
                    question.scale_max = Some(at.clamp(2, 10));
                }
            }
            Spot::Low(_) => question.scale_min_label = text(),
            Spot::High(_) => question.scale_max_label = text(),
            Spot::Currency(_) => question.currency_code = Some(typed.to_uppercase()),
            Spot::LineCurrency(_) => question.line_item_currency = Some(typed.to_uppercase()),
            Spot::Rule(_, rule) => {
                let rules = question.validation.get_or_insert_default();
                write_rule(rules, *rule, typed);
            }
            Spot::Points(_) => {
                let quiz = question.quiz.get_or_insert_default();
                quiz.points = typed.parse().unwrap_or(0.);
            }
            Spot::Key(_) => {
                let quiz = question.quiz.get_or_insert_with(|| Quiz {
                    points: 1.,
                    ..Quiz::default()
                });
                let answers = typed
                    .split(',')
                    .map(str::trim)
                    .filter(|one| !one.is_empty());
                quiz.correct_answers = Some(answers.collect::<Vec<_>>().into());
            }
            Spot::Praise(_) => question.quiz.get_or_insert_default().correct_feedback = text(),
            Spot::Blame(_) => question.quiz.get_or_insert_default().incorrect_feedback = text(),
            _ => {}
        }
    }
}

/// A new choice.
pub fn choice(label: String) -> Choice {
    Choice {
        id: new_id("opt"),
        label,
        ..Choice::default()
    }
}
/// Whether a choice of the question leads to somewhere of its own.
pub fn leads(question: &Question) -> bool {
    let mut options = question.options.iter().flatten();
    options.any(|option| option.branch.is_some())
}
pub fn option_mut<'a>(question: &'a mut Question, id: &str) -> Option<&'a mut Choice> {
    let mut options = question.options.iter_mut().flatten();
    options.find(|option| option.id == id)
}
/// The rows of a grid, or its columns.
pub fn cells_mut(question: &mut Question, rows: bool) -> &mut Vec<Cell> {
    match rows {
        true => question.grid_rows.get_or_insert_default(),
        false => question.grid_columns.get_or_insert_default(),
    }
}

fn target(kind: &str) -> Target {
    Target {
        kind: kind.to_owned(),
        ..Target::default()
    }
}
/// A target as one word, for a menu: `continue`, `submit` or `goto:<section>`.
pub fn target_word(target: Option<&Target>) -> String {
    match target {
        Some(target) if target.kind == "submit" => "submit".into(),
        Some(target) if target.kind == "goto" => {
            format!("goto:{}", target.section_id.as_deref().unwrap_or_default())
        }
        _ => "continue".into(),
    }
}
pub fn target_of(word: &str) -> Target {
    match word.strip_prefix("goto:") {
        Some(section) => Target {
            kind: "goto".into(),
            section_id: Some(section.to_owned()),
            ..Target::default()
        },
        None => target(if word == "submit" { word } else { "continue" }),
    }
}

/// Puts a question into a section. A choice that would lead back to it, or to a section that is gone, leads on.
fn put(mut question: Question, section: &str, gone: Option<&str>) -> Question {
    if question.section_id == section && gone.is_none() {
        return question;
    }
    for option in question.options.iter_mut().flatten() {
        let to = option.branch.as_ref();
        let to = to.filter(|to| to.kind == "goto");
        let to = to.and_then(|to| to.section_id.as_deref());
        if to.is_some() && (to == Some(section) || to == gone) {
            option.branch = None;
        }
    }
    question.section_id = section.to_owned();
    question
}
/// Amounts that name no currency are in dollars, and say so once the question is a new one.
fn in_currency(mut question: Question) -> Question {
    match question.sort {
        Sort::Currency => {
            question.currency_code.get_or_insert(CURRENCY.into());
        }
        Sort::LineItems => {
            question.line_item_currency.get_or_insert(CURRENCY.into());
        }
        _ => {}
    }
    question
}
/// Questions of another form, or of the model, as new ones of this form. The columns of a smart table and the sections
/// that a choice leads to belong to the form they come from.
pub fn copies(questions: Vec<Question>, is_quiz: bool) -> Vec<Card> {
    let copies = questions.into_iter().map(|question| {
        let mut copy = in_currency(question);
        copy.id = new_id("q");
        copy.base_field_id = None;
        copy.linked_field = None;
        if !is_quiz {
            copy.quiz = None;
        }
        for option in copy.options.iter_mut().flatten() {
            option.branch = None;
        }
        Card::Question(Box::new(copy))
    });
    copies.collect()
}
/// A new question, as the page begins one.
pub fn new_question(says: Says) -> Question {
    Question {
        id: new_id("q"),
        sort: Sort::MultipleChoice,
        title: says("forms.builder.defaultQuestionTitle", 0),
        options: Some(vec![choice(says("forms.builder.optionDefault", 1))]),
        ..Question::default()
    }
}
/// The columns that a question for several lines begins with.
pub fn line_columns(says: Says) -> Vec<Column> {
    let columns = [
        ("description", "text"),
        ("quantity", "number"),
        ("unitPrice", "currency"),
    ];
    let column = columns.map(|(id, sort)| Column {
        id: id.into(),
        label: says(&format!("forms.lineItems.{id}"), 0),
        sort: sort.into(),
        required: Some(true),
        ..Column::default()
    });
    column.into()
}

/// The answers of a key as one line. The page writes none for a grid's.
fn key(answers: &Value) -> String {
    let word = |one: &Value| match one {
        Value::String(text) => text.clone(),
        one => one.to_string(),
    };
    match answers {
        Value::Array(all) => all.iter().map(word).collect::<Vec<_>>().join(", "),
        Value::Number(one) => one.to_string(),
        _ => String::new(),
    }
}

fn read_rule(rules: &Validation, rule: Rule) -> String {
    let count = |count: Option<u32>| count.map(|count| count.to_string());
    let text = match rule {
        Rule::MinLength => count(rules.min_length),
        Rule::MaxLength => count(rules.max_length),
        Rule::Pattern => rules.pattern.clone(),
        Rule::Message => rules.pattern_message.clone(),
        Rule::Min => rules.min.map(number),
        Rule::Max => rules.max.map(number),
        Rule::MinSelected => count(rules.min_selected),
        Rule::MaxSelected => count(rules.max_selected),
        Rule::MinRows => count(rules.min_rows),
        Rule::MaxRows => count(rules.max_rows),
    };
    text.unwrap_or_default()
}
fn write_rule(rules: &mut Validation, rule: Rule, typed: &str) {
    let text = Some(typed.to_owned()).filter(|text| !text.is_empty());
    let count = typed.parse().ok();
    match rule {
        Rule::MinLength => rules.min_length = count,
        Rule::MaxLength => rules.max_length = count,
        Rule::Pattern => rules.pattern = text,
        Rule::Message => rules.pattern_message = text,
        Rule::Min => rules.min = typed.parse().ok(),
        Rule::Max => rules.max = typed.parse().ok(),
        Rule::MinSelected => rules.min_selected = count,
        Rule::MaxSelected => rules.max_selected = count,
        Rule::MinRows => rules.min_rows = count,
        Rule::MaxRows => rules.max_rows = count,
    }
}

/// Whether files of a kind are among those an answer may have.
pub fn takes(rules: Option<&Validation>, kind: &str) -> bool {
    let allowed = rules.and_then(|rules| rules.allowed_extensions.as_ref());
    let endings = UPLOADS.iter().find(|(id, _)| *id == kind);
    let mut endings = endings.iter().flat_map(|(_, endings)| endings.iter());
    let plain = |ending: &str| ending.trim_start_matches('.').to_lowercase();
    allowed.is_some_and(|allowed| {
        endings.any(|ending| allowed.iter().any(|one| plain(one) == **ending))
    })
}
/// Allows files of a kind, or no longer. With none left every file is allowed.
pub fn turn_upload(rules: &mut Validation, kind: &str, on: bool) {
    let Some((_, endings)) = UPLOADS.iter().find(|(id, _)| *id == kind) else {
        return;
    };
    let mut allowed = rules.allowed_extensions.take().unwrap_or_default();
    allowed.retain(|one| !endings.contains(&one.trim_start_matches('.').to_lowercase().as_str()));
    if on {
        allowed.extend(endings.iter().map(|&ending| ending.to_owned()));
    }
    rules.allowed_extensions = Some(allowed).filter(|allowed| !allowed.is_empty());
}
/// The numbers a menu offers, with the one that is set where that is another.
pub fn offered(usual: &[f64], own: f64) -> Vec<f64> {
    let mut all = usual.to_vec();
    if !all.contains(&own) {
        all.push(own);
        all.sort_by(f64::total_cmp);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::from_value;

    fn says(id: &str, at: usize) -> String {
        format!("{} {at}", id.rsplit('.').next().unwrap())
    }
    /// Two sections: `a`, a picture, `b` in the first, `c` in the second.
    fn draft() -> Draft {
        let form: Definition = from_value(json!({
            "id": "f", "title": "Form", "version": 3,
            "sections": [
                { "id": "two", "title": "Two", "order": 1, "nextAction": { "kind": "submit" } },
                { "id": "one", "title": "One", "order": 0, "nextAction": { "kind": "goto", "sectionId": "two" },
                  "layoutBlocks": [{ "id": "p", "kind": "image", "order": 1, "url": "https://example.org/p.png" }] },
            ],
            "questions": [
                { "id": "c", "sectionId": "two", "type": "email", "title": "C", "order": 2 },
                { "id": "a", "sectionId": "one", "type": "multiple_choice", "title": "A", "order": 0,
                  "options": [{ "id": "x", "label": "X", "branch": { "kind": "goto", "sectionId": "two" } },
                              { "id": "y", "label": "Y", "branch": { "kind": "submit" } }] },
                { "id": "b", "sectionId": "one", "type": "number", "title": "B", "order": 1 },
            ],
        }))
        .unwrap();
        Draft::of(&form)
    }
    fn order(draft: &Draft) -> Vec<Vec<String>> {
        let cards = draft.lists().into_iter();
        let ids = |cards: Vec<Card>| cards.iter().map(|card| card.id().to_owned()).collect();
        cards.map(ids).collect()
    }

    #[test]
    fn a_form_is_read_in_the_order_of_its_sections() {
        let draft = draft();
        assert_eq!(order(&draft), [vec!["a", "p", "b"], vec!["c"]]);
        let orders: Vec<_> = draft.questions.iter().map(|one| one.order).collect();
        assert_eq!(orders, [0., 1., 2.]);
    }
    #[test]
    fn a_card_goes_where_it_is_let_go() {
        let mut draft = draft();
        assert!(!draft.take((0, 1), (0, 1)), "before itself is where it is");
        assert!(!draft.take((0, 1), (0, 2)), "and so is behind itself");
        assert!(draft.take((0, 0), (0, 3)));
        assert_eq!(order(&draft), [vec!["p", "b", "a"], vec!["c"]]);
        assert_eq!(draft.block("p").unwrap().order, 0.);
        assert!(draft.take((0, 2), (1, 0)));
        assert_eq!(order(&draft), [vec!["p", "b"], vec!["a", "c"]]);
        let moved = draft.question("a").unwrap();
        assert_eq!((moved.section_id.as_str(), moved.order), ("two", 1.));
        // The first choice led to the section that the question is in now.
        let options = moved.options.as_ref().unwrap();
        let to = |at: usize| target_word(options[at].branch.as_ref());
        assert_eq!([to(0), to(1)], ["continue", "submit"]);
    }
    #[test]
    fn a_step_over_the_edge_leads_into_the_next_section() {
        let mut draft = draft();
        assert!(!draft.step("a", false));
        assert!(draft.step("a", true));
        assert_eq!(order(&draft), [vec!["p", "a", "b"], vec!["c"]]);
        assert!(draft.step("b", true));
        assert_eq!(order(&draft), [vec!["p", "a"], vec!["b", "c"]]);
        assert!(draft.step("b", false));
        assert_eq!(order(&draft), [vec!["p", "a", "b"], vec!["c"]]);
        assert!(!draft.step("c", true));
    }
    #[test]
    fn a_copy_is_a_question_of_its_own() {
        let mut draft = draft();
        let question = draft.question_mut("b").unwrap();
        question.sort = Sort::Currency;
        question.base_field_id = Some("column".into());
        question.linked_field = Some(true);
        let copy = draft.duplicate("b").unwrap();
        assert_eq!(draft.place(&copy), Some((0, 3)));
        let copy = draft.question(&copy).unwrap();
        assert_eq!(copy.title, "B");
        assert_eq!((&copy.base_field_id, copy.linked_field), (&None, None));
        assert_eq!(copy.currency_code.as_deref(), Some("USD"));
        assert_eq!(draft.question("b").unwrap().currency_code, None);
    }
    #[test]
    fn what_was_deleted_comes_back_to_where_it_stood() {
        let before = draft();
        let mut now = before.clone();
        now.remove("p");
        now.question_mut("b").unwrap().title = "Typed since".into();
        before.give_back(&mut now);
        assert_eq!(order(&now), order(&before));
        assert_eq!(now.question("b").unwrap().title, "Typed since");

        let mut now = before.clone();
        assert_eq!(now.remove_section("two").as_deref(), Some("one"));
        assert_eq!(order(&now), [vec!["a", "p", "b", "c"]]);
        now.question_mut("c").unwrap().title = "Typed since".into();
        before.give_back(&mut now);
        assert_eq!(order(&now), order(&before));
        assert_eq!(now.question("c").unwrap().title, "Typed since");
        let options = now.question("a").unwrap().options.as_ref().unwrap();
        assert_eq!(target_word(options[0].branch.as_ref()), "goto:two");
        assert_eq!(target_word(Some(&now.sections[0].next_action)), "goto:two");
    }
    #[test]
    fn several_lines_become_as_many_choices() {
        let mut draft = draft();
        let lines = ["One", "Two"].map(str::to_owned);
        draft.add_lines(&Spot::Choice("a".into(), "x".into()), &lines);
        let options = draft.question("a").unwrap().options.as_ref().unwrap();
        let labels: Vec<_> = options.iter().map(|one| one.label.as_str()).collect();
        assert_eq!(labels, ["X", "One", "Two", "Y"]);
        draft.turn("b", Sort::CheckboxGrid, "EUR", &says);
        let row = draft.question("b").unwrap().grid_rows.as_ref().unwrap()[0]
            .id
            .clone();
        draft.add_lines(&Spot::Row("b".into(), row), &lines);
        let question = draft.question("b").unwrap();
        assert_eq!(question.grid_rows.as_ref().map(Vec::len), Some(3));
        assert_eq!(question.grid_columns.as_ref().map(Vec::len), Some(2));
    }
    #[test]
    fn files_go_with_any_card() {
        let mut draft = draft();
        for card in [None, Some("one"), Some("a"), Some("p")] {
            assert!(draft.files(card).is_none());
            draft.set_files(card, vec![Attachment::default()]);
            assert_eq!(draft.files(card).map(<[_]>::len), Some(1), "{card:?}");
        }
    }
    #[test]
    fn another_kind_keeps_what_it_can_use() {
        let mut draft = draft();
        let question = draft.question_mut("a").unwrap();
        question.shuffle_options = Some(true);
        question.quiz = Some(Quiz {
            points: 4.,
            correct_answers: Some(json!(["X"])),
            ..Quiz::default()
        });
        draft.turn("a", Sort::Dropdown, "EUR", &says);
        let dropdown = draft.question("a").unwrap();
        let options = dropdown.options.as_ref().unwrap();
        assert_eq!(options.len(), 2);
        assert_eq!(target_word(options[0].branch.as_ref()), "goto:two");
        let quiz = dropdown.quiz.as_ref().unwrap();
        assert_eq!((quiz.points, quiz.manual_grading), (4., Some(true)));
        assert_eq!(quiz.correct_answers, None);

        draft.turn("a", Sort::Checkboxes, "EUR", &says);
        let boxes = draft.question("a").unwrap();
        assert!(
            boxes
                .options
                .iter()
                .flatten()
                .all(|one| one.branch.is_none())
        );
        assert_eq!(boxes.shuffle_options, Some(true));

        draft.turn("a", Sort::Currency, "EUR", &says);
        let amount = draft.question("a").unwrap();
        assert_eq!((&amount.options, amount.shuffle_options), (&None, None));
        assert_eq!(amount.currency_code.as_deref(), Some("EUR"));
        assert_eq!(amount.title, "A");
    }
    #[test]
    fn every_kind_begins_with_what_it_needs() {
        let mut draft = draft();
        for (sort, _) in KINDS {
            draft.turn("b", sort.clone(), "USD", &says);
            let one = draft.question("b").unwrap();
            assert_eq!(one.sort, sort);
            assert_eq!(
                one.options.as_ref().map(Vec::len),
                chooses(&sort).then_some(2)
            );
            let files = one.validation.as_ref().and_then(|rules| rules.max_files);
            assert_eq!(files, (sort == Sort::FileUpload).then_some(1));
            if matches!(sort, Sort::MultipleChoiceGrid | Sort::CheckboxGrid) {
                assert_eq!(one.grid_columns.as_ref().unwrap().len(), 2);
            }
        }
        assert_eq!(
            draft
                .question("b")
                .unwrap()
                .line_item_columns
                .as_ref()
                .unwrap()
                .len(),
            3
        );
    }
    #[test]
    fn a_column_of_a_table_keeps_its_type() {
        let mut one = Question {
            sort: Sort::Dropdown,
            linked_field: Some(true),
            ..Question::default()
        };
        let kinds = |one: &Question| -> Vec<Sort> {
            kinds_for(one).into_iter().map(|(sort, _)| sort).collect()
        };
        assert_eq!(kinds(&one), [Sort::MultipleChoice, Sort::Dropdown]);
        one.sort = Sort::Date;
        assert_eq!(kinds(&one), [Sort::Date]);
        one.linked_field = None;
        assert_eq!(kinds(&one).len(), 19);
        for sort in Sort::ALL {
            assert!(
                KINDS.iter().any(|(kind, _)| kind == sort),
                "{sort:?} is not offered"
            );
        }
    }
    #[test]
    fn a_section_that_goes_leaves_what_is_in_it() {
        let mut draft = draft();
        let third = draft.add_section("Three".into());
        assert_eq!(
            target_word(Some(&draft.sections[1].next_action)),
            "continue"
        );
        assert_eq!(target_word(Some(&draft.sections[2].next_action)), "submit");
        draft.insert(2, None, vec![Card::Question(Box::new(new_question(&says)))]);
        assert_eq!(draft.remove_section("one").as_deref(), Some("two"));
        assert_eq!(order(&draft)[0], ["a", "p", "b", "c"]);
        let to = &draft.question("a").unwrap().options.as_ref().unwrap()[0].branch;
        assert_eq!(to, &None);
        assert_eq!(draft.remove_section(&third).as_deref(), Some("two"));
        assert_eq!(draft.sections.len(), 1);
        assert_eq!(draft.remove_section("two"), None, "the last one stays");
    }
    #[test]
    fn what_is_added_stands_behind_the_card_in_hand() {
        let mut draft = draft();
        let one = Block {
            id: "t".into(),
            ..Block::default()
        };
        draft.insert(0, Some("a"), vec![Card::Block(Box::new(one.clone()))]);
        assert_eq!(order(&draft)[0], ["a", "t", "p", "b"]);
        draft.remove("t");
        draft.insert(1, Some("a"), vec![Card::Block(Box::new(one))]);
        assert_eq!(
            order(&draft)[1],
            ["c", "t"],
            "of another section: at the end"
        );
    }
    #[test]
    fn questions_of_another_form_leave_its_places_behind() {
        let mut question = draft().questions[0].clone();
        question.linked_field = Some(true);
        question.quiz = Some(Quiz::default());
        let Card::Question(copy) = copies(vec![question.clone()], false).remove(0) else {
            panic!("a question")
        };
        assert_ne!(copy.id, question.id);
        assert_eq!((copy.quiz, copy.linked_field), (None, None));
        assert!(
            copy.options
                .iter()
                .flatten()
                .all(|one| one.branch.is_none())
        );
        let Card::Question(copy) = copies(vec![question], true).remove(0) else {
            panic!("a question")
        };
        assert!(copy.quiz.is_some());
    }
    #[test]
    fn a_field_writes_what_the_server_understands() {
        let mut draft = draft();
        let rule = Spot::Rule("b".into(), Rule::Min);
        draft.write(&rule, "1.5");
        assert_eq!(draft.read(&rule), "1.5");
        draft.write(&rule, "");
        assert_eq!(
            draft
                .question("b")
                .unwrap()
                .validation
                .as_ref()
                .unwrap()
                .min,
            None
        );
        let key = Spot::Key("a".into());
        draft.write(&key, " X , ,Y,");
        assert_eq!(draft.read(&key), "X, Y");
        assert_eq!(draft.read(&Spot::Points("a".into())), "1");
        let end = Spot::ScaleMax("b".into());
        draft.write(&end, "1");
        assert_eq!(draft.read(&end), "2", "the least there is");
        draft.write(&end, "10");
        assert_eq!(draft.read(&end), "10");
        draft.write(&Spot::Choice("a".into(), "x".into()), "Tea");
        assert_eq!(draft.questions[0].options.as_ref().unwrap()[0].label, "Tea");
    }
    #[test]
    fn a_form_without_a_name_keeps_its_own() {
        let form = Definition {
            title: "Party".into(),
            version: 7.,
            ..Definition::default()
        };
        let mut draft = Draft::of(&form);
        draft.rewrite(&Spot::FormTitle, "  ".into(), Some(vec![Line::default()]));
        draft.rewrite(&Spot::FormText, "Come".into(), None);
        let sent = draft.sent(&form);
        assert_eq!(sent["title"], "Party");
        assert_eq!(sent["expectedVersion"], 7.);
        assert_eq!(sent["description"], "Come");
        assert_eq!(sent["theme"]["header"].get("titleFormat"), None);
    }
    #[test]
    fn kinds_of_files_are_turned_as_a_whole() {
        let mut rules = Validation {
            allowed_extensions: Some(vec![".PDF".into(), "zip".into()]),
            ..Validation::default()
        };
        assert!(takes(Some(&rules), "pdf") && !takes(Some(&rules), "image"));
        turn_upload(&mut rules, "pdf", false);
        assert_eq!(rules.allowed_extensions, Some(vec!["zip".to_owned()]));
        turn_upload(&mut rules, "drawing", true);
        assert!(takes(Some(&rules), "drawing"));
        rules.allowed_extensions = Some(vec!["pdf".into()]);
        turn_upload(&mut rules, "pdf", false);
        assert_eq!(rules.allowed_extensions, None);
        assert_eq!(offered(&[1., 5., 10.], 7.), [1., 5., 7., 10.]);
    }
}
