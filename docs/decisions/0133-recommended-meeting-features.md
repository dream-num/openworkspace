# 0133 One-click AI setup and meeting review

Date: 2026-12-22. Status: accepted. Extends [0054](0054-ai-features-are-turned-on.md) and [0130](0130-meeting-notes-video.md).

## Context

An administrator who connects models still has to select each meeting feature (AI-01, SET-013). Hosts need to know whether starting notes also shares the result with a conversation (AGH-180).

## Decision

Show administrators the eligible features, models and data before they enable recommendations. Include ready on-demand proposals, meeting recording transcription and meeting minutes. Keep background features unchecked in the manual checklist. Recheck the selected features and their prerequisites on confirmation. Respect explicit choices, including features previously turned off.

Recording permission requires separate deployment consent. Enabling recommendations leaves automatic recording, transcription, filing and minutes policies unchanged. New meetings wait for host review before posting minutes to Chat. An organizer can explicitly request automatic posting.

## Consequences

A host can request notes for a single meeting once recording is allowed and the required services are available. Existing meetings keep their saved choices. The [setup tests](../../apps/api/src/setup.test.ts) check activation, opt-outs and recording settings. The [meeting tests](../../modules/chat/server/meetings.test.ts) cover changes to review and thread links.
