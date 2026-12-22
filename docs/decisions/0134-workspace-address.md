# 0134 One workspace address for links and callbacks

Date: 2026-12-22. Status: proposed. Decision stage **prepare**. ENV-01, ENV-03, ENV-05, ACC-005 and RTC-026.

## Context

A meeting invitation can be prepared by a worker long after the original request. A server behind a reverse proxy can see a different hostname and scheme from those a recipient can open. An administrator may also need a local address while everyone receives links on the same public domain.

## Decision

Server core selects the primary origin at startup. An explicit deployment address wins, followed by the administrator's manual choice, active managed HTTPS, a confirmed browser origin and the listener. The installer supplies the authentication mode and leaves address selection to the platform. A cluster can reuse its join address. The browser learns the primary origin from server status. A separate development page can use its own origin.

Keep request handling separate. A trusted proxy can supply the last forwarded host and scheme for the current request. An exact alias is usable at that address. API calls, WebSockets and browser proofs remain on the current site. Sign-in redirects, invitation mail, background jobs and links people copy use the primary address. Never persist a request header as an installation setting. The operator confirms a browser address or enters an explicit origin.

The Admin page saves versioned, installation-wide settings in the data directory. Apply them together on restart so workers, identity and browser clients agree. The event carries only the revision and whether a restart is pending. Cluster operators distribute deployment settings to every node.

## Consequences

Direct local installations need no URL variable. A proxy deployment needs an operator to confirm its public address once or supply it at deployment. Review registered redirects, device credentials and previously distributed links when changing domains. A browser can check the web endpoint from its own network. Media transport, DNS, firewall and mail delivery remain separate concerns.
