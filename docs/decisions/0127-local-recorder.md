# 0127 Local recording tools on a single machine

Date: 2026-12-20. Status: accepted. Amends [0016](0016-heavy-work-optional-and-queued.md) for the single-machine recorder.

## Decision

A checkout with Recording selected and a host prepared by `ows install` offer private LGPL FFmpeg programs once in a terminal. Enter declines. Automation skips this optional download unless explicitly requested. A configured external recorder takes precedence. Administrators can skip installation or skip just one start. The recorder runs in a separate process with its own secret, disk directory and loopback listener. Container deployments keep the separate recorder profile.

The recorder can be ready while recording is forbidden. A deployment administrator can opt in across organizations in Admin. Organizations may restrict that decision. An explicit host denial always takes precedence. The initial value of both permission and automatic capture remains off.

## Distribution

Changes to the build inputs on main publish the recorder and Rust engines independently to GitHub Releases. The installer selects a tag derived from the matching inputs. Looking up the newest OWS release would tie a native fix to the product schedule and could select an incompatible build. The publisher stages a draft, verifies every uploaded digest, and then marks the component as a prerelease. Product release jobs accept only product tags beginning with `v`. Standalone publications leave the product's Latest release, server tarball, npm packages and container registry untouched.

## Consequences

Each prebuilt download has its own idle timeout. Every nonempty chunk renews it. The installers allow 60 seconds without progress for recorder tools and explicitly requested Rust engines. Optional Rust downloads allow 15 seconds without progress. Release metadata keeps a separate request deadline.

The installer verifies the release archive against its SHA-256 digest and checks both programs. Only a separate, explicit build command invokes a compiler. A matching prebuild saves setup time and lets hosts without compilers use the recorder. The release carries the matching sources, notices and build recipe. This follows the [FFmpeg exception](0019-licenses.md). See the [installation guide](../guides/installation.md#local-recording) for choices and prerequisites.

The recorder copies live streams and composes compatible tracks after capture for review. One low-priority job runs at a time. The player keeps the originals if composition fails. No second browser capture or client encoder is required. A deployment administrator chooses MP4 (H.264 and Opus, the default) or WebM (VP8 and Opus). The recorder keeps this choice with the session across retries and restarts. Both formats accept mixed VP8 and H.264 tracks. Forcing the live codec to follow the export would constrain browser negotiation and hardware acceleration. Audio-only mixes use Ogg. This avoids an additional AAC encoder. Available resolution depends on the publisher and layout.

OpenH264 Video Codec provided by Cisco Systems, Inc. Each host retrieves Cisco’s unmodified library directly and can disable and re-enable it. Bundling a self-built codec would lose the conditions attached to [Cisco’s binary](https://www.openh264.org/BINARY_LICENSE.txt). Commercial content and paid services may require separate licensing. The FFmpeg license alone cannot settle patent rights.
