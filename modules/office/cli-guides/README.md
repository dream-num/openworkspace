# Univer CLI authoring guides

The runtime Markdown files here are unmodified copies from the Univer CLI repository under its [Apache-2.0 license](LICENSE). The [manifest](manifest.json) records the source directory, pinned commit and SHA-256 hashes. Keep workspace transport, access control and tool mappings outside the upstream files.

Run `node scripts/sync-univer-skills.mjs <univer-cli-checkout> --check` to compare with the pinned revision. To upgrade after fetching the CLI, replace `--check` with a reviewed commit hash. Review the changes and compiler compatibility together. No local checkout or network is needed at runtime.
