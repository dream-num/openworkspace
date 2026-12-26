//! A form as the server has it, after `modules/forms/contracts/types.ts` and `platform/core/src/forms.ts`: the same
//! model as the page's. What a newer server adds is kept as it came (`more`), so that saving a form leaves it alone.

use ows_api::Capability;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

/// The answers to a form, by the ids of its questions.
pub type Answers = Map<String, Value>;

macro_rules! model {
    ($($(#[$outer:meta])* $name:ident { $($(#[$inner:meta])* $field:ident: $kind:ty,)* })*) => {$(
        $(#[$outer])*
        #[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
        #[serde(rename_all = "camelCase", default)]
        pub struct $name {
            $($(#[$inner])* pub $field: $kind,)*
            #[serde(flatten)]
            pub more: Map<String, Value>,
        }
    )*};
}

/// Kinds that the server names in words. One of a newer server is kept by its name.
macro_rules! kinds {
    ($($(#[$outer:meta])* $name:ident { $($kind:ident = $word:literal,)* })*) => {$(
        $(#[$outer])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($kind,)* Other(String) }
        impl $name {
            /// All of them, in the page's order.
            pub const ALL: &'static [Self] = &[$(Self::$kind,)*];
            pub fn word(&self) -> &str {
                match self { $(Self::$kind => $word,)* Self::Other(word) => word }
            }
        }
        impl From<&str> for $name {
            fn from(word: &str) -> Self {
                match word { $($word => Self::$kind,)* _ => Self::Other(word.to_owned()) }
            }
        }
        impl Default for $name {
            fn default() -> Self { Self::ALL[0].clone() }
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
                Ok(Self::from(String::deserialize(from)?.as_str()))
            }
        }
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                to.serialize_str(self.word())
            }
        }
    )*};
}

kinds! {
    /// What a question asks for.
    Sort {
        ShortAnswer = "short_answer",
        Paragraph = "paragraph",
        MultipleChoice = "multiple_choice",
        Checkboxes = "checkboxes",
        Dropdown = "dropdown",
        LinearScale = "linear_scale",
        Rating = "rating",
        MultipleChoiceGrid = "multiple_choice_grid",
        CheckboxGrid = "checkbox_grid",
        Date = "date",
        Time = "time",
        FileUpload = "file_upload",
        Person = "person",
        Department = "department",
        Number = "number",
        Currency = "currency",
        Email = "email",
        Phone = "phone",
        LineItems = "line_items",
    }
    /// What stands between the questions.
    BlockKind {
        Title = "section_title",
        Description = "description",
        Image = "image",
        Video = "video",
    }
    Status { Draft = "draft", Published = "published", Closed = "closed", }
    Identity {
        Verified = "verified",
        RespondentInput = "respondent_input",
        DoNotCollect = "do_not_collect",
    }
    GradeStatus {
        None = "none",
        Auto = "auto_graded",
        Pending = "pending_review",
        Graded = "graded",
        Released = "released",
    }
    /// What the person may do with a form.
    Mode { Editor = "editor", Reader = "reader", Respondent = "respondent", }
}

/// A field that `null` clears: `None` leaves it out, `Some(None)` clears it.
type Clears<T> = Option<Option<T>>;

model! {
    /// Words of one line that look alike. They end before `end`, counted in UTF-16 units of the plain text.
    Run {
        end: usize,
        #[serde(skip_serializing_if = "Option::is_none")] bold: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] italic: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] underline: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] link: Option<String>,
    }
    /// How a line of a text looks.
    Line {
        /// `ol` or `ul`.
        #[serde(skip_serializing_if = "Option::is_none")] list: Option<String>,
        runs: Vec<Run>,
    }
    Attachment { id: String, name: String, }
    Picture {
        #[serde(skip_serializing_if = "Option::is_none")] url: Option<String>,
        /// `data:image/…;base64,…`
        #[serde(skip_serializing_if = "Option::is_none")] data: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] alt: Option<String>,
    }
    /// How the title and the description of something look, and the files with it.
    Copy {
        #[serde(skip_serializing_if = "Option::is_none")] title_format: Option<Vec<Line>>,
        #[serde(skip_serializing_if = "Option::is_none")] description_format: Option<Vec<Line>>,
        #[serde(skip_serializing_if = "Option::is_none")] attachments: Option<Vec<Attachment>>,
    }
    /// Where the respondent goes next: `continue`, `submit`, or `goto` a section.
    Target {
        kind: String,
        #[serde(skip_serializing_if = "Option::is_none")] section_id: Option<String>,
    }
    Choice {
        id: String,
        label: String,
        #[serde(skip_serializing_if = "Option::is_none")] branch: Option<Target>,
        #[serde(skip_serializing_if = "Option::is_none")] image: Option<Picture>,
    }
    /// A row or a column of a grid.
    Cell { id: String, label: String, }
    Column {
        id: String,
        label: String,
        /// `text`, `number`, `currency` or `date`.
        #[serde(rename = "type")] sort: String,
        #[serde(skip_serializing_if = "Option::is_none")] required: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] min: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] max: Option<f64>,
    }
    Validation {
        #[serde(skip_serializing_if = "Option::is_none")] min: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] max: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] integer_only: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] min_length: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")] max_length: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")] pattern: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] pattern_message: Option<String>,
        /// `email` or `url`.
        #[serde(skip_serializing_if = "Option::is_none")] format: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] min_selected: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")] max_selected: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")] require_one_per_row: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] min_rows: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")] max_rows: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")] allowed_extensions: Option<Vec<String>>,
        #[serde(skip_serializing_if = "Option::is_none")] max_file_size_mb: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] max_files: Option<u32>,
    }
    Quiz {
        points: f64,
        /// Texts, a number, or an object by the ids of a grid's rows. A respondent never gets it.
        #[serde(skip_serializing_if = "Option::is_none")] correct_answers: Option<Value>,
        #[serde(skip_serializing_if = "Option::is_none")] correct_feedback: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] incorrect_feedback: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] manual_grading: Option<bool>,
        /// Only in what a respondent gets.
        #[serde(skip_serializing_if = "Option::is_none")] show_point_values: Option<bool>,
    }
    Question {
        id: String,
        section_id: String,
        order: f64,
        #[serde(rename = "type")] sort: Sort,
        title: String,
        #[serde(skip_serializing_if = "Option::is_none")] description: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] title_format: Option<Vec<Line>>,
        #[serde(skip_serializing_if = "Option::is_none")] description_format: Option<Vec<Line>>,
        #[serde(skip_serializing_if = "Option::is_none")] attachments: Option<Vec<Attachment>>,
        #[serde(skip_serializing_if = "Option::is_none")] image: Option<Picture>,
        #[serde(skip_serializing_if = "Option::is_none")] placeholder: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] read_only: Option<bool>,
        required: bool,
        /// The column of the smart table that its answers go to.
        #[serde(skip_serializing_if = "Option::is_none")] base_field_id: Option<String>,
        /// The table owns the column's name, type and choices.
        #[serde(skip_serializing_if = "Option::is_none")] linked_field: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] options: Option<Vec<Choice>>,
        #[serde(skip_serializing_if = "Option::is_none")] allow_other: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] shuffle_options: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] scale_min: Option<i32>,
        #[serde(skip_serializing_if = "Option::is_none")] scale_max: Option<i32>,
        #[serde(skip_serializing_if = "Option::is_none")] scale_min_label: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] scale_max_label: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] rating_max: Option<u32>,
        /// `star`, `heart` or `thumb`.
        #[serde(skip_serializing_if = "Option::is_none")] rating_icon: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] grid_rows: Option<Vec<Cell>>,
        #[serde(skip_serializing_if = "Option::is_none")] grid_columns: Option<Vec<Cell>>,
        #[serde(skip_serializing_if = "Option::is_none")] include_time: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] include_year: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] currency_code: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] line_item_columns: Option<Vec<Column>>,
        #[serde(skip_serializing_if = "Option::is_none")] line_item_quantity_column: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] line_item_unit_price_column: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] line_item_amount_column: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] line_item_currency: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] validation: Option<Validation>,
        #[serde(skip_serializing_if = "Option::is_none")] quiz: Option<Quiz>,
    }
    /// A title, a text, a picture or a video between the questions of a section.
    Block {
        id: String,
        kind: BlockKind,
        order: f64,
        #[serde(skip_serializing_if = "Option::is_none")] title: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] description: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] title_format: Option<Vec<Line>>,
        #[serde(skip_serializing_if = "Option::is_none")] description_format: Option<Vec<Line>>,
        #[serde(skip_serializing_if = "Option::is_none")] attachments: Option<Vec<Attachment>>,
        #[serde(skip_serializing_if = "Option::is_none")] url: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] data: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] alt: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] caption: Option<String>,
    }
    Section {
        id: String,
        title: String,
        order: f64,
        next_action: Target,
        #[serde(skip_serializing_if = "Option::is_none")] description: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] title_format: Option<Vec<Line>>,
        #[serde(skip_serializing_if = "Option::is_none")] description_format: Option<Vec<Line>>,
        #[serde(skip_serializing_if = "Option::is_none")] attachments: Option<Vec<Attachment>>,
        #[serde(skip_serializing_if = "Option::is_none")] layout_blocks: Option<Vec<Block>>,
    }
    /// Where a picture is cut, in percent of what stands over.
    Position { x: f64, y: f64, }
    /// The font and the size of one kind of text.
    Letters {
        #[serde(skip_serializing_if = "Option::is_none")] font: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] size: Option<f64>,
    }
    Typography {
        #[serde(skip_serializing_if = "Option::is_none")] header: Option<Letters>,
        #[serde(skip_serializing_if = "Option::is_none")] question: Option<Letters>,
        #[serde(skip_serializing_if = "Option::is_none")] body: Option<Letters>,
    }
    Theme {
        accent_color: String,
        background_color: String,
        #[serde(skip_serializing_if = "Option::is_none")] header_image_url: Option<String>,
        /// `default`, `formal` or `playful`.
        #[serde(skip_serializing_if = "Option::is_none")] font_style: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")] header_artwork: Clears<String>,
        #[serde(skip_serializing_if = "Option::is_none")] header_image_data: Clears<String>,
        #[serde(skip_serializing_if = "Option::is_none")] header_position: Clears<Position>,
        #[serde(skip_serializing_if = "Option::is_none")] header: Option<Copy>,
        #[serde(skip_serializing_if = "Option::is_none")] typography: Option<Typography>,
    }
    QuizConfig {
        enabled: bool,
        /// `immediately` or `after_review`.
        release_mode: String,
        show_missed_questions: bool,
        show_correct_answers: bool,
        show_point_values: bool,
        #[serde(skip_serializing_if = "Option::is_none")] default_points: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] lock_records_on_grade: Option<bool>,
    }
    DepartmentTarget { department_id: String, include_descendants: bool, }
    Audience {
        kind: String,
        #[serde(skip_serializing_if = "Option::is_none")] user_ids: Option<Vec<String>>,
        #[serde(skip_serializing_if = "Option::is_none")] group_ids: Option<Vec<String>>,
        #[serde(skip_serializing_if = "Option::is_none")] org_role_ids: Option<Vec<String>>,
        #[serde(skip_serializing_if = "Option::is_none")] departments: Option<Vec<DepartmentTarget>>,
    }
    Publishing {
        audience: Audience,
        #[serde(skip_serializing_if = "Option::is_none")] mapped_fields_only: Option<bool>,
        collect_identity: Identity,
        anonymous_internal: bool,
        limit_one_response: bool,
        allow_edit_after_submit: bool,
        accepting_responses: bool,
        #[serde(skip_serializing_if = "Option::is_none")] shuffle_questions: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")] closing_at: Clears<f64>,
        #[serde(skip_serializing_if = "Option::is_none")] max_responses: Clears<f64>,
        notify_owners: bool,
        #[serde(skip_serializing_if = "Option::is_none")] prefillable_question_ids: Option<Vec<String>>,
    }
    PostSubmit {
        confirmation_message: String,
        send_copy_to_respondent: bool,
        show_submit_another: bool,
    }
    /// A form as its editors and the readers of its answers have it.
    Definition {
        id: String,
        file_id: String,
        base_file_id: String,
        table_id: String,
        table_name: String,
        linked_sheet_file_id: Option<String>,
        upload_folder_id: Option<String>,
        public_token: Option<String>,
        status: Status,
        title: String,
        description: String,
        theme: Theme,
        sections: Vec<Section>,
        questions: Vec<Question>,
        quiz_config: QuizConfig,
        publishing: Publishing,
        post_submit: PostSubmit,
        template_id: Option<String>,
        version: f64,
        created_at: f64,
        updated_at: f64,
        published_at: Option<f64>,
        closed_at: Option<f64>,
    }
    Challenge { nonce: String, prompt: String, token: String, expires_at: f64, }
    /// A form as those have it who fill it in.
    Asked {
        id: String,
        title: String,
        description: String,
        status: Status,
        accepting_responses: bool,
        requires_sign_in: bool,
        sign_in_reasons: Vec<String>,
        theme: Theme,
        sections: Vec<Section>,
        questions: Vec<Question>,
        quiz_enabled: bool,
        show_point_values: bool,
        collect_identity: Identity,
        anonymous_internal: bool,
        limit_one_response: bool,
        allow_edit_after_submit: bool,
        shuffle_questions: bool,
        closing_at: Option<f64>,
        max_responses: Option<f64>,
        prefillable_question_ids: Option<Vec<String>>,
        post_submit: PostSubmit,
        challenge_required: Option<bool>,
        challenge: Option<Challenge>,
        ai_disclosure: Option<Value>,
    }
    /// What `forms.form.get` answers.
    Read {
        mode: Mode,
        can_edit: bool,
        can_read_responses: bool,
        requires_sign_in: bool,
        sign_in_reasons: Vec<String>,
        form: Option<Definition>,
        respondent_form: Option<Asked>,
    }
    ManualGrade {
        points: f64,
        feedback: Option<String>,
        graded_by: Option<String>,
        graded_at: Option<f64>,
    }
    Outcome {
        question_id: String,
        points_earned: f64,
        points_possible: f64,
        correct: Option<bool>,
        manual_pending: Option<bool>,
        feedback: Option<String>,
        correct_answers: Option<Value>,
    }
    /// One person's answers.
    Response {
        id: String,
        form_id: String,
        base_record_id: Option<String>,
        respondent_user_id: Option<String>,
        respondent_name: Option<String>,
        respondent_email: Option<String>,
        respondent_input_email: Option<String>,
        answers: Answers,
        score_earned: Option<f64>,
        score_possible: Option<f64>,
        grade_status: GradeStatus,
        grade_released_at: Option<f64>,
        manual_grades: Option<std::collections::HashMap<String, ManualGrade>>,
        question_grades: Option<Vec<Outcome>>,
        record_locked: bool,
        version: f64,
        created_at: f64,
        updated_at: f64,
    }
    /// What submitting answers.
    Submitted {
        response: Response,
        confirmation_message: String,
        show_submit_another: bool,
        allow_edit_after_submit: bool,
    }
    Responses { responses: Vec<Response>, total: f64, }
    Share { label: String, count: f64, percent: f64, }
    Numeric { min: f64, max: f64, average: f64, sum: f64, }
    /// The answers to one question together.
    Stats {
        question_id: String,
        title: String,
        #[serde(rename = "type")] sort: Sort,
        answered_count: f64,
        distribution: Option<Vec<Share>>,
        numeric: Option<Numeric>,
        /// How often each column was chosen in each row.
        grid_distribution: Option<Map<String, Value>>,
        recent_text: Option<Vec<String>>,
    }
    QuizSummary {
        average_score: f64,
        median_score: f64,
        min_score: f64,
        max_score: f64,
        possible_score: f64,
        graded_count: f64,
        pending_review_count: f64,
        released_count: f64,
    }
    Summary {
        form_id: String,
        total_responses: f64,
        accepting_responses: bool,
        quiz_summary: Option<QuizSummary>,
        questions: Vec<Stats>,
    }
    AiTheme { theme: String, count: f64, examples: Vec<String>, }
    AiSummary {
        form_id: String,
        total_responses: f64,
        overview: String,
        themes: Vec<AiTheme>,
        open_questions_analyzed: f64,
    }
    /// What the model proposes for a form that is there.
    Suggested { form_id: String, questions: Vec<Question>, options: Option<Vec<String>>, }
    Published {
        form: Definition,
        public_url: Option<String>,
        requires_sign_in: bool,
        sign_in_reasons: Vec<String>,
    }
    Unpublished { form: Definition, locked_records: f64, }
    Linked { form: Definition, sheet_file_id: String, synced_count: f64, }
    Released { released_count: f64, response_ids: Vec<String>, }
}

/// The capabilities with the answers above. What they take is written with `json!`, as a form goes in as a whole.
macro_rules! calls {
    ($($name:ident = $id:literal => $answer:ty,)*) => {$(
        pub struct $name;
        impl Capability for $name {
            const ID: &'static str = $id;
            type Input = Value;
            type Output = $answer;
        }
    )*};
}
calls! {
    Get = "forms.form.get" => Read,
    Update = "forms.form.update" => Definition,
    Publish = "forms.form.publish" => Published,
    Unpublish = "forms.form.unpublish" => Unpublished,
    LinkSheet = "forms.sheet.link" => Linked,
    Submit = "forms.response.submit" => Submitted,
    List = "forms.response.list" => Responses,
    Mine = "forms.response.mine" => Responses,
    Change = "forms.response.update" => Response,
    Remove = "forms.response.delete" => Value,
    Summarize = "forms.response.summary" => Summary,
    Grade = "forms.quiz.grade" => Response,
    Release = "forms.quiz.release" => Released,
    Suggest = "forms.ai.suggest" => Suggested,
    SummarizeInWords = "forms.ai.summarize" => AiSummary,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_form_comes_back_as_it_came() {
        let form = json!({
            "id": "one", "sectionId": "first", "order": 1.0, "type": "multiple_choice", "title": "Which?", "required": true,
            "options": [{ "id": "a", "label": "A", "branch": { "kind": "goto", "sectionId": "last" } }],
            "titleFormat": [{ "runs": [{ "end": 3, "bold": true }] }],
            "ofLater": { "kept": true },
        });
        let read: Question = serde_json::from_value(form.clone()).unwrap();
        assert_eq!(read.sort, Sort::MultipleChoice);
        assert_eq!(serde_json::to_value(&read).unwrap(), form);
        // A kind that this client does not know yet is kept as well.
        let later = json!({ "type": "signature" });
        let read: Question = serde_json::from_value(later).unwrap();
        assert_eq!(serde_json::to_value(&read).unwrap()["type"], "signature");
    }
}
