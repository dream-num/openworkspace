# Open Workspace CLI

Use `ows` to connect to an existing Open Workspace server from a terminal, script or coding agent. For self-hosting, install [openworkspace.io](https://www.npmjs.com/package/openworkspace.io), which already includes `ows`. Install just one package globally per environment.

## Sign in

Use Node.js 24.7.0 or later and npm. During the beta, the `latest` tag follows the current beta release. Replace the example address with the URL your terminal can reach.

```sh
npm install -g @openworkspace.io/cli
ows login --server https://workspace.example.com --scope read
```

Open the link printed in the terminal, enter the device code and confirm the workspace. The example requests read access. For editing, sign in again with `--scope "read write"` and review the permissions before approving.

## Use the workspace

```sh
ows whoami
ows drive file list --table
ows skills get core
ows --help
```

Run `ows logout` to sign out. To use the CLI without a global installation, prefix each command with `npx @openworkspace.io/cli` in place of `ows`.

```sh
npx @openworkspace.io/cli login --server https://workspace.example.com --scope read
npx @openworkspace.io/cli whoami
```

[Website](https://openworkspace.io) · [Source](https://github.com/dream-num/openworkspace) · [Issues](https://github.com/dream-num/openworkspace/issues)

Open Workspace is licensed under Apache-2.0. See the included `LICENSE` and `NOTICE` files for terms and third-party notices.
