# 0129 One replay per Meet capture

Date: 2026-12-21. Status: accepted. The controls are superseded by [0130](0130-meeting-notes-video.md). Amends [0015](0015-calls-meetings-and-minutes.md).

## Decision

The lobby and host preferences offer AI meeting notes and video recording. Notes include sound, a transcript and a cited summary for the organizer. Video can start on the same timeline during audio capture. Requesting private notes during video processing uses the entire selected recording. The recording keeps its existing Drive access rules. Transcript and summary access remain separate.

Older requests for notes from eligible transcripts gave no consent to record sound. Only an explicit audio opt-in starts the recorder for notes. Recording policy, installed modules, a working recorder and authorized models still apply.

## Consequences

Keeping every source indefinitely would permit later per-person playback and new transcriptions, at the cost of retaining duplicate media. For new complete Meet captures the verified mix replaces the source files. A single continuous microphone can supply its own replay. Durable processing removes temporary objects when no longer needed. Missing mixes, incompatible durations, partial recordings and incomplete speech work keep the sources needed to recover. Previously stored recordings stay unchanged.

The recording revision, participant metadata, offsets and transcript segment ids survive cleanup. A citation seeks in meeting time. A person can reopen or correct an existing transcript after cleanup. A mixed replay alone cannot produce a new speaker-attributed transcript.
