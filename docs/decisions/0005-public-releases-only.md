# 0005 Package sources and the Univer SDK exception

Date: 2026-11-20. Status: accepted.

## Context

Sites needs two-way binding between a page and a sheet. The implementation must be reproducible from the dependencies available to contributors.

## Decision

1. Use released versions from the public registry by default. Do not commit copies of unpublished packages.
2. The exception dated 2026-12-13 covers published Univer Insider builds. Pin the Web, CLI and Collaboration SDKs to the same exact version across the root and covers installs. Only the three existing SDK scopes may use the Univer Insider registry. The PDF binding follows the version required by exchange-node. This exception does not cover the Labs packages.
3. Implement sheet bindings through Univer's public API. Defer features that require unpublished packages.
4. Sites owns the [binding contracts](../design/sites.md). Adopting a different provider requires a new decision.

## Consequences

- Insider builds also need access to the Univer Insider registry. No credentials are stored in the repository.
- The work for bound sites is larger: it includes the part that connects a page's elements to a sheet, in both directions. [design/sites.md](../design/sites.md) splits it: first on the server, with the headless Univer that is already installed, then in the browser once the collaboration write path (W8) is there.
- Run `pnpm update:univer <exact-version>` after all SDKs publish. This updates the two lockfiles, the headless override, the PDF binding and the SDK metadata used in exports. Run `pnpm install --frozen-lockfile` and `pnpm verify` before merging. Check that headless-univer still needs the cover renderer only in its declarations.
