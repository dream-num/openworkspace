# 0157 Download the Office viewer and importer on first local preview

Date: 2026-12-30. Status: proposed.

## Context

[Local Office preview](0156-local-office-preview.md) requires a signed importer and viewer (DT5, DAT-15, DT9, DAT-26). A workspace can serve online editors without packaging desktop assets. Fetching the components at sign-in also costs bandwidth for people who never open a local file.

## Decision

Publish the signed inventory and components with the installers. On the first local open, download the required components automatically from the [desktop publisher](../../apps/desktop/README.md#releases). Reuse the existing signature, compatibility, rollback and integrity checks. Share an installation across concurrent file opens. Cache the pair locally and offer a manual retry on failure. Remove the scheduled download and the dependency on the workspace preview endpoint.

An uploaded Office file in Drive can need the same viewer after the connection is lost. Prepare the components in the background when an online preview has received a complete original that the account may keep. Offline, read that account's cached bytes directly into the importer. Keep the original under Drive's existing retention and permission rules. Do not create a second copy or depend on the web application's cached scripts.

## Consequences

The publisher can observe the connection, desktop version and requested component names. No document information or workspace credentials accompany these requests. A private build can select its own release locations or leave the list empty to disable downloads. A usable cached pair works offline. The [release checks](../../apps/desktop/DESIGN.md#check-a-preview-release) test recovery after a download failure and offline use. The server routes remain available for older clients.
