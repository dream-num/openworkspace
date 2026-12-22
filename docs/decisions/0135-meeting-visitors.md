# 0135 Meeting visitors with shared links or personal invitations

Date: 2026-12-22. Status: proposed. Decision stage **discuss**. RTC-022, RTC-026, GLB-028 and BP2.

## Context

A customer booking an appointment needs to join the call without enrolling in the organizer's workspace. An ordinary meeting code can appear in shared calendars. A meeting organizer may also want to share an invitation in a chat without collecting addresses or installing Calendar or mail. A shared invitation alone would require redistributing it to everyone whenever a host withdraws one invitation.

## Decision

A regular meeting code grants no sign-in exemption. A host or co-host may explicitly issue a shared guest link if the organization and meeting allow guests. Require a passcode by default, offer host approval through the existing waiting room and offer open entry only when the organization administrator permits it. All three modes use the same guest lobby. A trusted-domain-only policy rules out shared links because they cannot verify an address. Replacing or revoking a link ends access for its visitors.

Keep personal email invitations optional and off by default. A host can issue a personal link and a passcode together by email when the organization permits it. Meet checks the invitation, the guest policies and the address restrictions. The visitor supplies a display name. RTC assigns the guest role, checks the meeting again on lease renewal and uses its usual single-use signaling grant. The visitor receives no workspace credentials.

Calendar can request the same invitation inside the transaction that reserves a slot or writes an event. The mail queue receives the message in that transaction. The event holds only the reference needed to withdraw access. An earlier email-only invitation has no passcode expiry and confers no visitor access after upgrade.

## Consequences

Anyone with an open link can join. Forwarding an entire password invitation shares access. Approval lets the host decide whom to admit. A display name identifies a participant on screen and makes no claim about legal identity. A host can revoke one address without interrupting others. Turning off the policy blocks visitor access even for invitations already sent. [Meet's design](../../modules/meet/DESIGN.md#visitors-without-an-account) describes the lifetime and limits.
