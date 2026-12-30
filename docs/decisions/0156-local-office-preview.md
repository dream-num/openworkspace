# 0156 Local Office preview

Date: 2026-12-30. Status: proposed.

## Context

A person needs to inspect a spreadsheet, document or presentation before deciding whether to share it with the workspace (DT5, DAT-15). Uploading it for conversion would expose its contents. Bundling every editor and a native converter would increase every installation and couple editor updates to client releases.

## Decision

Distribute a signed Desktop component via the configured workspace using the release trust root (DT9, DAT-26). The signed inventory pairs an exact Univer version with the import binaries for each supported target. Version the preview protocol separately from the workspace build. Cache the compressed viewer and install the importer once by digest after sign-in. Validate a candidate on a sample before activating it and retain the previous working pair. Open only in a separate, read-only web view whose origin can serve one document. Keep the frame in memory. The person explicitly uploads the original to create an online copy.

The renderer uses [the existing web view](0146-web-views-in-the-desktop-client.md) and the Office preview hook. Its loopback server works independently of [offline editing](0150-the-desktop-client-without-a-network.md) and has no upstream or pending edits.

## Consequences

A first preview needs a reachable server with the signed assets. A cached release works without the network. The importer is a separate process with bounded time, memory and output. This does not provide an operating system network sandbox. The [binary license](../licenses.md) permits the linked Desktop component only. Future SDK upgrades must update the checksums and test the pair together. See the [release checks](../../apps/desktop/DESIGN.md#check-a-preview-release), [native tests](../../apps/desktop/computer/src/preview/tests.rs) and [server tests](../../apps/api/src/desktop-release.test.ts).
