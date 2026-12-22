# 0131 Automatic renewal of the free Univer license

Date: 2026-12-22. Status: proposed. Amends the runtime selection in [0007](0007-development-license.md).

## Context

A self-hosted installation needs to keep its editors and document tools working through a license rotation. The development license shipped with the source expires and is limited to local development. Separate enrollment by each browser or worker would give one installation several identities.

## Decision

The Office server owns enrollment and renewal. Explicit host credentials and the administrator's upload take precedence, in that order. Without either, Office uses the free license issued by Univer for this product. The bundled development pair remains the offline fallback. Operators can disable the outbound calls in [deployment settings](../guides/installation.md#automatic-office-license).

The signed product manifest ships in the server package. The installation key, token and grant live in the shared [sealed secret store](0012-settings-and-secrets.md) under a separate installation profile. This preserves the administrator's upload revision and lets processes share one identity. The bus carries only a change notification.

## Consequences

Enrollment runs in the background. Deployment administrators can check now through the same renewal service. Simultaneous checks reuse one request and cluster members observe the shared admission limit. Refreshing node reports only reads state. The SDKs check a new grant before it replaces a working pair. A failed refresh keeps the current grant only until expiry. A rejected installation continues to use its original identity for retries. An editor reads the current browser token when it opens. The server key and installation credentials stay on the server (CFG-05, ENV-04, AT-44).
