# 0157 Confirm view access for new Chat pictures on Send

Date: 2026-12-30. Status: proposed.

## Context

Every pasted screenshot creates a private Drive upload under [decision 0026](0026-chat-files-and-guests.md). Asking about each new file interrupts a sequence of screenshots in the same conversation. CHAT-041 and CHAT-042 require the sender to see who needs access and control the grant. CHAT-063 requires a warning about guests.

## Decision

Show the viewer count in the attachment status for [new pictures in internal conversations](../../modules/chat/DESIGN.md#pasting-and-sending-attachments). Send confirms the displayed choice. Keep the source of each picture in memory for that draft alone. Remembering a sharing choice for a conversation could also expose an existing Drive file attached later.

A failed delivery keeps the original message ID and the number of viewers shown at Send. The outbox checks access again before retrying a grant. When a guest joins or the offer no longer applies, automatic delivery pauses. The sender can review the current audience on Retry.

## Consequences

The existing send capability grants viewer access through Drive and rolls back new grants on a failed send. Access follows conversation membership. Save to Drive first to review permissions at send time. The [browser tests](../../tests/chat-media.spec.ts) cover repeated sends and the boundary with existing files.
