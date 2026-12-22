# 0063 Listening states follow the voice input design standard

Date: 2026-11-24. Status: accepted. Applies point 2 of [decision 0062](0062-phone-layouts-follow-the-design-standard.md) to one more case.

## Context

The [voice input comparison](../ui/voice-input.md) records the idle states of Google Docs voice typing and the Google Chat recording menu on 2026-11-24. It has no measurements for active listening or the Gemini web composer.

## Decision

1. **The idle state is compared** with what was read, part by part, in [ui/voice-input.md](../ui/voice-input.md), each difference with its reason.
2. **The listening and transcribing states follow the design standard**: the interface pack's tokens for colors, type and shapes, and Material Design 3 where the tokens say nothing. Their shape, the level meter, the time, the words, then Cancel, Stop and Send with Send as the filled button, stays as [the design](../design/voice-input.md) describes it from the published descriptions of the Gemini app.
3. **`tests/voice-composer.spec.ts` holds them**, with the keyboard and screen reader cases. It replaces the side-by-side capture as the acceptance for these states.
4. **A later reading informs.** If the Gemini web app or a listening state is read one day, its measures are recorded in the same page, and the component follows them where they agree with the standard.

## Alternatives

- Requiring a side-by-side comparison for every state would leave V1 waiting for measurements. The design standard and interaction tests provide acceptance criteria for the remaining states.

## Consequences

- V1 is done.
- The component has no list of languages to choose from, where Docs has a select. That is a function, not a measure, and is noted in [ui/voice-input.md](../ui/voice-input.md) for the package that mounts the voice input in Chat and in Copilot.
