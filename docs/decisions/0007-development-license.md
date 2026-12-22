# 0007 Univer development license for local use

Date: 2026-11-20. Status: accepted. [Decision 0085](0085-apache-2-license.md) covers the Open Workspace source license.

## Context

The editors, cover renderer and server-side Office SDKs need a consistent runtime license for local development and tests.

## Decision

The repository has permission to include the Univer development license distributed with [univer-workspace](https://github.com/dream-num/univer-workspace) for use on `localhost` and `127.0.0.1`. Only the generated [browser](../../platform/core/src/license.ts) and [server](../../platform/server-core/src/license.ts) files may carry this license. Maintainers refresh both with `pnpm license:sync` when it rotates.

## Consequences

- Keep the server key out of browser bundles. Never print, log or copy license values into documentation or commit messages.
- For other origins or multi-node collaboration, follow the [Office configuration guide](../guides/installation.md#configure-an-office-multi-node-license). Keep deployment credentials outside version control.
