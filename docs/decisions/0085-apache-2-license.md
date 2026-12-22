# 0085 Open Workspace source license

Date: 2026-12-08. Status: accepted (BP71, RD.1).

## Context

People installing or redistributing Open Workspace need to identify the terms for the workspace source and for the components it uses.

## Decision

Open Workspace source code is licensed under the [Apache License, Version 2.0](../../LICENSE). See [NOTICE](../../NOTICE) for attribution and separate terms. Univer SDK packages retain their own licenses. [Decision 0007](0007-development-license.md) covers the bundled development runtime license.

## Consequences

The workspace package manifests declare `Apache-2.0` (BP72, RDY-BP-001). Release builds use the package metadata in the software bill of materials. [Decision 0019](0019-licenses.md) defines the dependency policy and the [dependency inventory](../licenses.md) lists third-party licenses.
