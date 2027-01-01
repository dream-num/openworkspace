# 0130 Video as an option within AI meeting notes

Date: 2026-12-21. Status: accepted. Amends the Meet controls in [0129](0129-meeting-replay.md).

## Context

Independent controls let a host start video without a transcript to follow during review. The host also had to work out whether selecting both would create two replays.

## Decision

In Meet, hosts enable **AI meeting notes** to receive a summary, a timed transcript and one audio replay. They can then include video. Adding video during a call preserves the earlier sound and keeps one timeline. Stopping notes stops capture. Disabling scheduled notes clears the video selection.

## Consequences

The recording notice, permissions and separate access to notes and replay still apply (RTC-037, RTC-039, RTC-048). Older preferences, organization policies and programmatic recording requests keep their original scope. Requesting private notes on an existing recording requires an explicit action. No new model access is inferred from recording consent.

Both the lobby and Host controls check the meeting revision before saving. A conflict reloads the latest settings. If recording is installed without the notes services, hosts can still see and cancel a previously scheduled recording.

## Follow-up for existing recordings and access

One replay also applies when the recorder could only save part of a meeting. If a verified replay is available, it is the only playback and download in Meet. The player synchronizes older, separate files on the original timeline when no verified mix exists. This keeps older meetings accessible without reprocessing them or requiring the reader to pick individual devices. Only a combined or single file can be downloaded from this view.

New Meet recordings filed in Drive keep the organizer as owner and the recording starter as editor. Inviting someone to a meeting no longer grants playback automatically. The organizer can share through Drive. Existing file grants stay in place. Each session's chat and attachments retain their own access rules whether or not anyone recorded it.
