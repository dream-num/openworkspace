//! All of today's places refer to the same launch, team, schedule and files.
use super::{State, unavailable};
use jiff::{Timestamp, ToSpan, civil::Weekday, tz::TimeZone};
use ows_client::api::Answer;
use serde_json::{Value, json};

const MAILBOX: &str = "priya@northstar.example";
const HOUR: i64 = 3_600_000;

impl State {
    fn schedule(&self) -> Vec<Value> {
        let s = &self.words;
        let zone = TimeZone::system();
        let day = Timestamp::from_millisecond(self.started + 600_000)
            .unwrap()
            .to_zoned_datetime(zone.clone())
            .date();
        let sessions = [
            ("planning", "814-352-001", &s.minutes, 10),
            ("rehearsal", "814-352-002", &s.rehearsal, 14),
            ("launch", "814-352-003", &s.launch, 16),
        ];
        sessions.into_iter().map(|(id,code,title,hour)|{
            let start=day.at(hour,0,0,0).to_zoned_datetime(zone.clone()).unwrap().timestamp().as_millisecond();
            json!({"id":id,"code":code,"title":title,"link":format!("#/meet/{id}"),
                "host":self.people[1],"invitees":["me","marcus"],"cohosts":[],
                "start":start,"end":start+HOUR,"timeZone":zone.iana_name().unwrap_or("UTC"),
                "calendarEventId":id,"conversation":{"id":"launch"},"files":["brief","budget","minutes"],
                "access":"workspace","guests":false,"allowAttendingAgents":false,
                "createdAt":self.started-86_400_000,"revision":1,"you":"invitee"})
        }).collect()
    }

    /// Keep the next working days useful on the desk even after the launch ends.
    fn calendar(&self) -> Vec<Value> {
        let mut days = self.schedule();
        let zone = TimeZone::system();
        let today = Timestamp::from_millisecond(self.started + 600_000)
            .unwrap()
            .to_zoned_datetime(zone.clone())
            .date();
        let weekdays = today
            .series(1.day())
            .skip(1)
            .filter(|date| !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday));
        for (i, (title, date)) in self.words.follow_ups.iter().zip(weekdays).enumerate() {
            let start = date
                .at([10, 14, 11, 15][i], 0, 0, 0)
                .to_zoned_datetime(zone.clone())
                .unwrap()
                .timestamp()
                .as_millisecond();
            days.push(
                json!({"id":format!("follow-{i}"),"title":title,"start":start,
                "end":start+HOUR/2,"timeZone":zone.iana_name().unwrap_or("UTC")}),
            );
        }
        days
    }

    fn event(&self, meeting: &Value) -> Value {
        let stamp =
            |key: &str| Timestamp::from_millisecond(meeting[key].as_i64().unwrap()).unwrap();
        let start = stamp("start");
        let end = stamp("end");
        let local = |at: Timestamp| {
            at.to_zoned_datetime(TimeZone::system())
                .strftime("%Y-%m-%dT%H:%M:%S")
                .to_string()
        };
        let id = &meeting["id"];
        let detail = if id == "rehearsal" {
            &self.words.invitation
        } else {
            &self.words.brief_body
        };
        json!({"id":id,"event":id,"uid":id,"calendar":"team","recurrenceId":local(start),
            "time":{"kind":"zoned","start":local(start),"end":local(end),"timeZone":meeting["timeZone"]},
            "start":start.to_string(),"end":end.to_string(),"title":meeting["title"],"description":detail,
            "attendees":self.people,"attachments":[],"busy":true,"visibility":"default","recurring":false,
            "color":"#1967d2","canEdit":false,"meeting":meeting["code"].is_string(),"version":1,"createdBy":"elena",
            "createdAt":start.to_string(),"updatedAt":start.to_string()})
    }

    fn project(&self) -> Value {
        let s = &self.words;
        let at = Timestamp::from_millisecond(self.started)
            .unwrap()
            .to_string();
        // Use the same local day as the meetings, including around midnight.
        let date = Timestamp::from_millisecond(self.started + 600_000)
            .unwrap()
            .to_zoned_datetime(TimeZone::system())
            .date()
            .to_string();
        let milestones: Vec<_> = self
            .tasks
            .iter()
            .map(|task| {
                json!({"id":task["id"],"title":task["title"],"date":date,
                "done":task["state"]=="done","taskIds":[task["id"]]})
            })
            .collect();
        let members: Vec<_> = self.people.iter().map(|p| {
            json!({"userId":p["id"],"name":p["name"],"role":"member","addedBy":"me","addedAt":at})
        }).collect();
        let binding = |kind: &str, id: &str, title: &str| {
            let role = match kind {
                "meet.meeting" => "meeting",
                "chat.conversation" => "chat_space",
                _ => "supporting",
            };
            json!({"id":format!("{kind}-{id}"),"projectId":"atlas",
            "resource":{"workspace":"team","type":kind,"id":id},"title":title,"bindingRole":role,"addedBy":"me","addedAt":at})
        };
        let mut bindings = vec![
            binding("drive.file", "brief", &s.brief),
            binding("drive.file", "budget", &s.budget),
            binding("drive.file", "minutes", &s.minutes),
            binding("meet.meeting", "rehearsal", &s.rehearsal),
            binding("chat.conversation", "launch", &s.launch),
        ];
        for task in &self.tasks {
            let mut link = binding(
                "todos.item",
                task["id"].as_str().unwrap(),
                task["title"].as_str().unwrap_or_default(),
            );
            link["taskSchedule"] = json!({"state":task["state"],"overdue":false,"createdAt":at,"updatedAt":at,
                "createdBy":self.people[0],"assignee":self.people[0],"version":1});
            bindings.push(link);
        }
        let update = if let Some(item) = self.follow_up() {
            format!(
                "{} · {}",
                s.assigned,
                item["title"].as_str().unwrap_or_default()
            )
        } else {
            self.update().to_owned()
        };
        json!({"id":"atlas","workspaceId":"team","title":s.launch,"summary":s.brief_body,
            "state":"active","ownerId":"me","participants":members,"bindings":bindings,
            "progress":{"version":1,"updates":[{"id":"launch","text":update,"health":"onTrack","author":"elena","at":at,"next":s.invitation}],"pending":[]},
            "plan":{"objective":s.brief_body,"milestones":milestones,"dependencies":[]},
            "openFindingsCount":0,"activeWatchesCount":0,"reportsCount":0,"createdBy":"me",
            "createdAt":at,"updatedAt":at,"version":1})
    }

    fn letters(&self) -> Vec<Value> {
        let s = &self.words;
        let messages = [
            ("rehearsal", "elena", &s.elena, &s.rehearsal, &s.invitation),
            ("quote", "marcus", &s.marcus, &s.budget, &s.reply),
            ("brief", "elena", &s.elena, &s.brief, &s.brief_body),
        ];
        messages.into_iter().enumerate().map(|(i, (id, sender, name, subject, body))| {
            json!({"id":id,"messageId":id,"threadId":id,
                "from":format!("{name} <{sender}@northstar.example>"),"to":[MAILBOX],
                "subject":subject,"receivedAt":self.started-i as i64*HOUR,
                "preview":body,"text":body,"unread":false,"attachments":[],"cc":[],"folders":["inbox"]})
        }).collect()
    }

    pub(super) fn launch(&mut self, name: &str, input: &Value) -> Answer<Value> {
        let s = &self.words;
        let at = self.started;
        let files = || {
            let mut files: Vec<_> = self
                .files
                .iter()
                .enumerate()
                .map(|(i, f)| f.metadata(&self.people[1], at - i as i64 * 60_000))
                .collect();
            for (id, name) in [
                ("brand", &s.brand),
                ("launch-kit", &s.materials),
                ("records", &s.records),
            ] {
                files.push(json!({"id":id,"name":name,"kind":"folder","parentId":null,
                    "owner":self.people[0],"mine":true,"role":"owner","createdAt":at,"modifiedAt":at}));
            }
            files
        };
        let answer = match name {
            "organization.member.list" => Value::Array(self.people.iter().map(|p|json!({
                "userId":p["id"],"name":p["name"],"role":"member","state":"active","source":"local","joinedAt":at
            })).collect()),
            "/workspace-api/files" | "drive.file.list" => Value::Array(files()),
            path if path.starts_with("/workspace-api/files/") => {
                let id = path.strip_prefix("/workspace-api/files/");
                files().into_iter().find(|file| id == file["id"].as_str()).ok_or_else(unavailable)?
            }
            "drive.drive.list" | "drive.label.definition.list" | "drive.file.label.list" => json!([]),
            "meet.meeting.list" => json!({"meetings":self.schedule()}),
            "meet.meeting.get" => self.schedule().iter()
                .find(|m| m["id"] == input["meeting"] || m["code"] == input["code"])
                .map(|m| json!({"meeting":m}))
                .ok_or_else(unavailable)?,
            "meet.preferences.get" => json!({"preferences":{"noiseSuppression":true,"studioSound":false,
                "appearanceTouchUp":"off","lightingAdjustment":false,"recordingQuality":"standard","updatedAt":at}}),
            "meet.attendee.notes.list" => json!({"notes":[{"id":"notes","workspace":"team","call":"previous","meeting":"planning",
                "meetingTitle":s.minutes,"person":"me","agentId":"assistant","agentName":"Atlas",
                "spokeUpdate":false,"summary":s.brief_body,"items":[
                    {"id":"one","kind":"decision","text":s.reply,"speaker":s.marcus,"at":at-HOUR},
                    {"id":"two","kind":"proposal","text":s.invitation,"speaker":s.elena,"at":at-HOUR}
                ],"createdAt":at,"updatedAt":at}]}),
            "meet.agenda.get" => json!({"agenda":{"workspace":"team","meeting":input["meeting"],"goal":s.brief_body,
                "phase":"planned","autoAdvance":false,"revision":1,"updatedAt":at,"parked":[],
                "items":[{"id":"review","title":s.review,"owner":"me","ownerName":s.priya,"minutes":10,"status":"upcoming","decisions":[],"actions":[]},
                    {"id":"slides","title":s.confirm,"owner":"marcus","ownerName":s.marcus,"minutes":30,"status":"upcoming","decisions":[],"actions":[]},
                    {"id":"stream","title":s.stream,"owner":"elena","ownerName":s.elena,"minutes":20,"status":"upcoming","decisions":[],"actions":[]}]},
                    "timekeeping":{"now":at,"warningReached":false,"overrun":false,"closingSoon":false},"hands":[],"missing":[]}),
            "meet.session.list" | "rtc.call.list" => {
                let call=json!({"id":"previous","workspace":"team","origin":{"type":"meeting","id":"planning"},
                    "mode":"video","state":"ended","title":s.minutes,"createdBy":"elena","createdAt":at-2*HOUR,
                    "startedAt":at-2*HOUR,"endedAt":at-HOUR,"policyRevision":1,"revision":1,"mediaEpoch":1,
                    "policy":{"locked":false,"publish":{"audio":"all","video":"all","screen":"all"},"endsWithStarter":false}});
                let show=input["meeting"].is_null()||input["meeting"]=="planning";
                json!({"calls":if show{vec![call]}else{vec![]}})
            }
            "meet.file.list" => json!({"files":[]}),
            "calendar.worklocation.list" => json!({"enabled":false,"weekly":[],"people":[]}),
            "calendar.calendar.list" => json!([{"id":"team","name":s.launch,"color":"#1967d2","primary":true,
                "owner":self.people[0],"access":"owner","organization":"team","version":1}]),
            "calendar.event.list" => {
                let bound = |key: &str| input[key].as_str()?.parse::<Timestamp>().ok().map(|t| t.as_millisecond());
                let from = bound("from");
                let to = bound("to");
                let events: Vec<_> = self.calendar().iter()
                    .filter(|m| from.is_none_or(|v| m["end"].as_i64().unwrap() > v))
                    .filter(|m| to.is_none_or(|v| m["start"].as_i64().unwrap() < v))
                    .map(|m| self.event(m))
                    .collect();
                json!({"timeZone":input["timeZone"],"from":input["from"],"to":input["to"],"occurrences":events})
            }
            "calendar.event.get" => self.calendar().iter().find(|m|m["id"]==input["event"]).map(|m|self.event(m)).ok_or_else(unavailable)?,
            "projects.project.list" => {
                let project = self.project();
                json!({"goals":[project],"cards":[project]})
            }
            "projects.project.get" => self.project(),
            "projects.preferences.get" => json!({"value":{},"version":1}),
            "projects.project.digest" => json!({"partial":false,"signals":[]}),
            "projects.project.report.list" => json!({"reports":[]}),
            "projects.project.watch.list" => json!({"watches":[]}),
            "projects.project.advisor.list" => json!({"findings":[]}),
            "knowledge.source.list" => json!({"sources":[]}),
            "projects.identity.me" => json!({"workspaceId":"team","userId":"me","canInitiateGoal":false,
                "initiationPolicyMode":"assigned","activeGoals":[],"hasActiveCollectorIdentity":false,"hasActiveDeciderIdentity":false,
                "updatedAt":Timestamp::from_millisecond(at).unwrap().to_string()}),
            "mail.status.get" => json!({"configured":true,"ready":true,"selfHosted":true,"mode":"local","abilities":[]}),
            "mail.mailbox.list" => json!({"mailboxes":[{"address":MAILBOX,"name":s.priya,"provider":"local","kind":"personal",
                "primary":true,"rights":{"read":true,"sendAs":true},"abilities":[{"ability":"drafts","available":true}]}]}),
            "mail.folder.list" => json!({"mailbox":MAILBOX,"folders":[{"folder":"inbox","total":3,"unread":0},{"folder":"drafts","total":self.drafts.len(),"unread":0}],"labels":[]}),
            "mail.message.search" => {
                let letters=match input["folder"].as_str(){
                    Some("drafts") => self.drafts.clone(),
                    Some("inbox" | "all")|None => self.letters(),
                    _ => vec![],
                };
                json!({"mailbox":MAILBOX,"messages":letters,"total":letters.len(),"position":0})
            }
            "mail.thread.get" => {
                let letter=self.letters().into_iter().find(|m|m["id"]==input["message"]).ok_or_else(unavailable)?;
                json!({"mailbox":MAILBOX,"id":letter["id"],"subject":letter["subject"],"messages":[letter]})
            }
            "mail.draft.save" => {
                if input["attachments"].as_array().is_some_and(|a|!a.is_empty()) {return Err(unavailable());}
                let id=if let Some(id)=input["draft"].as_str(){
                    id.to_owned()
                }else{
                    let id=format!("draft-{}",self.next_draft);
                    self.next_draft+=1;
                    id
                };
                let now=Timestamp::now().as_millisecond();
                let mut draft=json!({"id":id,"from":MAILBOX,"to":[],"cc":[],"bcc":[],"subject":"","text":"",
                    "attachments":[],"savedAt":now,"receivedAt":now,"unread":false,"draft":true});
                for key in ["subject","text","html","to","cc","bcc"] {
                    if let Some(value)=input.get(key){draft[key]=value.clone();}
                }
                draft["preview"]=draft["text"].clone();
                self.drafts.retain(|old|old["id"]!=id);
                self.drafts.insert(0,draft.clone());
                json!({"mailbox":MAILBOX,"draft":draft})
            }
            "mail.draft.get" => {
                let draft=self.drafts.iter().find(|d|d["id"]==input["draft"]).ok_or_else(unavailable)?;
                json!({"mailbox":MAILBOX,"draft":draft})
            }
            "mail.draft.discard" => {
                self.drafts.retain(|d|d["id"]!=input["draft"]);
                json!({"mailbox":MAILBOX,"draft":input["draft"],"discarded":true})
            }
            "transcription.transcript.get" if input["transcript"]=="planning" => self.transcript(),
            "minutes.summary.find" if input["transcript"]=="planning" => json!({"summary":"notes","canGenerate":false}),
            "minutes.summary.get" if input["summary"]=="notes" => self.summary(),
            "copilot.session.list" => Value::Array(self.sessions()),
            "copilot.session.read" => return self.conversation(input),
            _ => return Err(unavailable()),
        };
        Ok(answer)
    }
}
