//! The files of a recording, as they are named and saved. Nothing here plays them: they are Ogg, WebM and MP4, which
//! the browser and the person's own players read.

use super::Recording;
use gpui::{App, Context, Window};
use ows_api::recording::recording_get::Object;
use ows_client::transfer;
use ows_ui::{
    Calls, Route, Words, files, open,
    parts::{toast, toast_problem},
    share::{Shared, manage},
};
use std::path::PathBuf;

/// Work with the independent document. Neither action shares the meeting.
pub(super) fn document(file: Shared, share: bool, window: &mut Window, cx: &mut App) {
    if share {
        manage(file.role("viewer"), window, cx);
    } else {
        open(Route::of(["file", &file.id]), window, cx);
    }
}

/// One verified replay can be saved. For older recordings the player synchronizes
/// the surviving files in the browser. Do not offer individual devices as downloads.
pub fn download(recording: &Recording) -> Option<&Object> {
    let [file] = recording.objects.as_slice() else {
        return None;
    };
    Some(file)
}

/// Saves a file of a recording where the person says.
pub fn save<V: 'static>(
    recording: &Recording,
    object: &Object,
    window: &Window,
    cx: &mut Context<V>,
) {
    let route = format!(
        "/workspace-api/recording/recordings/{}/objects/{}?download=1",
        recording.id, object.name
    );
    let name = match object.media_type.as_str() {
        "audio/ogg" => "meeting.ogg",
        "video/mp4" => "meeting.mp4",
        "video/webm" => "meeting.webm",
        _ => "meeting",
    };
    files::place(name, window, cx, move |_, path, window, cx| {
        fetch(route, path, window, cx);
    });
}

fn fetch<V: 'static>(route: String, path: PathBuf, window: &Window, cx: &mut Context<V>) {
    let name = path.file_name().unwrap_or_default();
    let name = name.to_string_lossy().into_owned();
    cx.work_in(
        window,
        move |api| transfer::download(&api, &route, &path, |_, _| true),
        move |_, answer, window, cx| match answer {
            Ok(_) => saved(&name, window, cx),
            Err(error) => toast_problem(&error, window, cx),
        },
    );
}

/// Saves text the workspace wrote, where the person says.
pub fn save_text<V: 'static>(name: &str, text: String, window: &Window, cx: &mut Context<V>) {
    files::place(name, window, cx, move |_, path, window, cx| {
        let name = path.file_name().unwrap_or_default();
        let name = name.to_string_lossy().into_owned();
        match std::fs::write(&path, text) {
            Ok(()) => saved(&name, window, cx),
            Err(error) => {
                let error = ows_ui::CallError::Unreadable(error.to_string());
                toast_problem(&error, window, cx);
            }
        }
    });
}

fn saved(name: &str, window: &mut Window, cx: &mut App) {
    let given = [("name", name.into())];
    toast(cx.text_with("meet.detail.saved", &given), window, cx);
}

/// Plays a recording in the page of its file, from a passage of its transcript where one is named.
pub fn play(
    recording: &str,
    passage: Option<(
        &ows_api::transcription::transcript_get::Transcript,
        &ows_api::transcription::transcript_get::Segment,
    )>,
    window: &mut Window,
    cx: &mut App,
) {
    let mut route = Route::of(["file", recording]);
    if let Some((transcript, segment)) = passage {
        route = route
            .with("transcript", transcript.id.clone())
            .with("transcriptRevision", transcript.revision.to_string())
            .with("segment", segment.segment_id.clone())
            .with("startMs", segment.start_ms.to_string())
            .with("endMs", segment.end_ms.to_string());
    }
    open(route, window, cx);
}
