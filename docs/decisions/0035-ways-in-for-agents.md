# 0035 Ways in for agents: MCP for every agent, the command line for agents with a shell, toolsets, skills from the server, errors with a hint

Date: 2026-11-21. Status: accepted for the direction. Formats are proposed.

## Context

Some agents have a shell and can run commands in scripts or CI. Others need a remote endpoint. Both need the same capabilities, guidance and error handling so they can recover from a failed request without repeating a write. See the [agent requirements](../requirements-agent-friendly.md) and decision 0028.

## Decision

1. **Both, from the one catalog, each for whom it fits.** MCP is the way for every agent, and the endpoint is part of the workspace server, so a self-hosted deployment has it with nothing to install. The command line is the way for agents that run commands, scripts and CI; it keeps no tool list in their context and composes with other commands. A person's "Connect an AI assistant" page gives both.
2. **Toolsets on MCP**, `core` by default, others by module or purpose in the address; scopes and access, not toolsets, decide what is allowed.
3. **Guidance from the server**, versioned with it: server instructions, MCP skills with a fallback tool, and `openworkspace skills get` on the command line, from the same files.
4. **One error shape everywhere**: `code`, `message`, `detail`, `hint`, `retryable`, `retryAfter`; 401 for sign-in on MCP and exit code 3 on the command line, as X2 already has; unknown results retried with the same idempotency key.
5. **Results that fit**: cut at 100,000 characters with a cursor, binaries as download addresses.
6. **Execution and access.** Agents use the workspace's declared tools. The server does not execute code submitted by clients (decision 0002). Organizations can restrict and revoke OAuth grants (decision 0023).

## Consequences

- The roadmap gets X7: toolsets, server instructions and skills, the "Connect an AI assistant" page, the error fields `hint` and `retryable`, results cut with a cursor.
- `platform/core`'s standard error gains `hint`, `retryable` and `retryAfter` by addition, in a commit of its own.
- The command line gains `skills get` and `skills list`; its exit codes stay those of X2.
