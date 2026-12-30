//! What was submitted is what is read, however often its files were changed since.

use ows_client::{Address, Api, Client, transfer};
use ows_ui::{Language, Route, Workspace, open, review::Reading};
use ows_web::testing::{Stage, Stages, play};
use serde_json::{Value, json};
use std::time::Duration;

fn call(api: &Api, id: &str, input: Value) -> Value {
    api.call_value(id, &input)
        .unwrap_or_else(|error| panic!("{id}: {error}"))
}
fn id_of(api: &Api) -> String {
    let session: Value = api.get("/workspace-api/session").unwrap();
    let id = &session["principal"]["user"]["id"];
    id.as_str().unwrap().to_owned()
}

/// The colleague who asks.
fn asker() -> Api {
    let address = std::env::var("OWS_TOUR").unwrap();
    let cookie = std::env::var("OWS_TOUR_OTHER").expect("OWS_TOUR_OTHER names a cookie");
    let cookie = std::fs::read_to_string(cookie).unwrap();
    let address = Address::parse(&address).unwrap().unencrypted();
    Api::with_cookie(&Client::default(), address, cookie.trim(), "en-US")
}

/// A sheet with a document, a picture and a file nobody else may see, submitted and changed afterwards.
struct Request {
    asker: Api,
    sheet: String,
    doc: String,
    picture: String,
    secret: String,
    approval: String,
}
impl Request {
    fn new(reviewer: &str) -> Self {
        let asker = asker();
        let make = |kind: &str, name: &str| {
            let made = call(
                &asker,
                "office.document.create",
                json!({ "kind": kind, "name": name }),
            );
            made["id"].as_str().unwrap().to_owned()
        };
        let sheet = make("sheet", "Travel budget");
        let doc = make("doc", "Travel policy");
        let secret = make("doc", "Private forecast");
        let picture = paint(&asker, None, [30, 120, 220]);
        let reads = json!({ "kind": "user", "id": reviewer });
        for id in [&sheet, &doc, &picture] {
            let input = json!({ "id": id, "subject": reads, "role": "viewer" });
            call(&asker, "drive.access.grant", input);
        }
        let mut this = Self {
            asker,
            sheet,
            doc,
            picture,
            secret,
            approval: String::new(),
        };
        this.write(1200, "Economy class for every flight.");
        let input = json!({
            "fileId": this.sheet, "approvers": [{ "kind": "user", "userId": reviewer }],
            "attachmentIds": [this.doc, this.picture, this.secret],
            "message": "Please check the total against the policy.",
        });
        let asked = call(&this.asker, "drive.approval.request", input);
        this.approval = asked["id"].as_str().unwrap().to_owned();
        // The materials change under the request. The request itself stays about what was sent.
        this.policy("Business class from now on.");
        paint(&this.asker, Some(&this.picture), [220, 60, 40]);
        this
    }
    fn write(&self, amount: i64, policy: &str) {
        let rows = json!([["Item", "Amount"], ["Flights", amount], ["Hotel", 800]]);
        let input = json!({ "id": self.sheet, "cell": "A1", "rows": rows });
        call(&self.asker, "office.sheet.write", input);
        self.policy(policy);
    }
    fn policy(&self, words: &str) {
        let input = json!({ "id": self.doc, "text": words });
        call(&self.asker, "office.doc.write", input);
    }
    fn destroy(&self) {
        let _ = self
            .asker
            .call_value("drive.file.unlock", &json!({ "id": self.sheet }));
        for id in [&self.sheet, &self.doc, &self.picture, &self.secret] {
            call(&self.asker, "drive.file.trash", json!({ "id": id }));
            let path = format!("/workspace-api/files/{id}");
            let _: Value = self.asker.delete(&path).unwrap();
        }
    }
}

/// Sends a picture of one colour, as a new file or in the place of one.
fn paint(api: &Api, file: Option<&str>, colour: [u8; 3]) -> String {
    let folder = std::env::temp_dir().join(format!("ows-review-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Route.png");
    let picture = image::RgbImage::from_fn(1200, 700, |x, y| {
        let line = (x / 40 + y / 40) % 2 == 0;
        image::Rgb(colour.map(|part| if line { part } else { part / 2 }))
    });
    picture.save(&path).unwrap();
    let to = transfer::Destination {
        name: file.is_none().then(|| "Route.png".into()),
        media_type: file.is_none().then(|| "image/png".into()),
        file: file.map(str::to_owned),
        ..Default::default()
    };
    let sent = transfer::upload(api, &path, &to, |_, _| true);
    std::fs::remove_dir_all(folder).unwrap();
    sent.unwrap().unwrap()
}

fn go(stage: &Stage, route: Route) {
    stage.update(|window, cx| open(route, window, cx));
}
/// Whether the page shows the older version and nothing of the file as it is now.
async fn older(stage: &Stage) {
    stage.wait("page-drawn").await;
    let page = stage.page().await;
    // The editor has canvases of no size too, for what it measures.
    let drawn = "[...document.querySelectorAll('.office-historical-canvas canvas')]\
                 .some(canvas => canvas.clientWidth > 200)";
    page.wait(drawn).await;
    let live = page
        .run(
            "return String([...document.querySelectorAll('canvas')].filter(canvas => \
             !canvas.closest('.office-historical-canvas') && canvas.checkVisibility()).length)",
        )
        .await;
    assert_eq!(live, "0", "the file as it is now is not on the screen");
    stage.pass(Duration::from_millis(900)).await;
}

async fn decided(stages: &Stages) {
    let (look, language) = match std::env::var("OWS_LANGUAGE").as_deref() {
        Ok("zh") => ("google:dark", Language::Chinese),
        _ => ("clear:light", Language::English),
    };
    let entries = vec![ows_drive::entry()];
    let stage = stages
        .shell("review", look, language, (1280., 800.), entries)
        .await;
    let me = id_of(&stage.update(|_, cx| Workspace::of(cx).api.clone()));
    let request = Request::new(&me);
    go(
        &stage,
        Reading::approval(&request.sheet, &request.approval).route(),
    );
    stage.wait("approval").await;
    stage.wait("version 1").await;
    older(&stage).await;
    stage.shot("submitted").await;
    // One of the materials is nobody's business but the asker's. It is said, and stands in no list.
    stage.wait("hidden-material").await;

    // The document as it was when the request went out.
    stage.click("read Travel policy").await;
    older(&stage).await;
    stage.wait("at 2 / 3").await;
    stage.shot("attachment").await;
    // The picture is the client's own, in the version that was sent, and is made larger.
    stage.click("next").await;
    stage.wait("picture").await;
    stage.shot("picture").await;
    for _ in 0..3 {
        stage.click("zoom-in").await;
    }
    stage.shot("picture-larger").await;
    stage.click("zoom-reset").await;
    stage.click("expand").await;
    stage.wait_gone("approval").await;
    stage.shot("expanded").await;
    stage.click("expand").await;
    stage.wait("approval").await;
    stage.click("previous").await;
    older(&stage).await;

    // A window with room for one of both: the decision first, and the file when it is asked for.
    stage.resize(700., 760.).await;
    stage.pass(Duration::from_millis(400)).await;
    stage.shot("narrow").await;
    stage.click("expand").await;
    stage.wait_gone("approval").await;
    stage.shot("narrow-file").await;
    stage.click("expand").await;
    stage.resize(1280., 800.).await;

    stage.click("approve").await;
    stage.wait("approval-comment").await;
    stage.shot("decision").await;
    stage.wait("confirm").await;
    stage.shot("confirm").await;
    stage.click("confirm").await;
    stage.wait_gone("confirm").await;
    stage.pass(Duration::from_millis(800)).await;
    stage.shot("decided").await;
    let known = json!({ "id": request.approval });
    let known = call(&request.asker, "drive.approval.get", known);
    assert_eq!(known["status"], "approved");
    assert_eq!(known["versionNumber"], 1);

    // Without a decision, as an approval of another kind opens its files. A version nobody has is said to be missing.
    let files = vec![
        ows_ui::review::Submitted::new(&request.sheet, Some(1)),
        ows_ui::review::Submitted::new(&request.doc, Some(99)),
        ows_ui::review::Submitted::new(&request.picture, None),
    ];
    go(
        &stage,
        Reading::of(&request.sheet, None, files.clone()).route(),
    );
    older(&stage).await;
    stage.shot("files").await;
    stage.click("next").await;
    stage.wait("version-missing").await;
    stage.shot("missing").await;
    stage.click("next").await;
    stage.wait("unpinned").await;
    stage.wait("picture").await;
    stage.shot("unpinned").await;
    request.destroy();
    stage.close();
}

pub fn main() {
    play(async |stages| {
        decided(stages).await;
        println!("decided ... ok");
    });
}
