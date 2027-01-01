# 0154 From installing the desktop client to the first workspace

Date: 2026-12-29. Status: proposed. Adds to [decision 0139](0139-native-desktop-client.md), items 4, 5 and 12.

## Context

The desktop client begins by asking for the address of a workspace (SET-005, DT1). People come to that question in four ways, and one field serves them badly:

- They download the client from their workspace's own page, which knows the address they are then asked to type.
- An organization installs it for them, on many computers at once.
- They belong to more than one workspace, as whoever works with a customer or keeps one at home does. The client held one session, so the second workspace ended the first.
- They have no workspace. They cannot see what the client is for without a server, and running one means installing Node.js or Docker.

The project is self-hosted, so no address can be built in, and the package has to be the same for everybody: a package made for each organization would need a build and a signature for each.

## Decision

1. **The first window is the first step, not a welcome before it.** Where the address is known it shows the address and one button to sign in. Where it is not, two short lines say what the product is, above the field for the address, with two ways on for whoever has none: a message to send to an administrator, and trying it on this computer. There is no page to click through first.
2. **An address that came with the client is an offer.** It is shown, and nothing is sent there before the person presses. It comes from the first of these that has one:
   - what the person had open last,
   - what the organization's management of the computer says: a configuration profile on macOS, a policy or the installer's `/WORKSPACE=` on Windows, `/etc/open-workspace/desktop.conf` on Linux,
   - on Windows, the installer's own file name, which the workspace's server gives it: `Open-Workspace-work.example.com-setup.exe`. The bytes stay those the project signed. Where the package comes from the project's own release, as a redirect, the name says nothing.
   - On macOS and Linux nothing of a download reaches the installed client. There the page's own link, "Open and sign in", does it after installing.
3. **The client remembers several workspaces and has one open.** Each has a session of its own in the system's keychain. Going to another ends no session, and signing out ends one. Notices, calls and the sync folder belong to the workspace that is open.
4. **A person can explore offline or install a workspace on their computer.** The project publishes, beside each release, one archive for each system with the server, the page and Node.js. The client fetches it when the person asks to, checks it by the rules of an update ([decision 0139](0139-native-desktop-client.md), item 9), starts it, and normally ends it when the client quits.
   - By default it listens on `127.0.0.1` alone, on a port of its own, and answers only what is addressed to it by this computer's names, so that no page of the internet reaches it through a name that points here.
   - The deployment administrator can enable [team access](../guides/desktop.md#let-other-computers-connect) at first invitation. The host keeps the original database and loopback identity, opens a second HTTPS listener for one local subnet and stays alive when the desktop exits. Copying the live database could split a team's work. Installing a system service would require a second provisioning path. The trade-off is that the user must stay signed in and reopen the workspace after reboot.
   - Quick demo uses the native apps with a disposable in-memory workspace. It needs no server, credentials or saved session.
   - A fresh installation uses accounts and the [first-use wizard](../requirements-first-run.md), including the industry examples. Setup leads to the usual desktop consent. Earlier personal workspaces keep their mode and data.
   - Its content lies apart from what the client keeps, and apart from a workspace somebody runs with `npx`. Removing the client asks about it, and keeps it unless the person says otherwise.
   - The client manages the program under This computer. Admin manages the organization. No administrator of another workspace sees that it is there.

### Alternatives

- **A public workspace of the project to try.** Nothing to fetch, and what a person tries would lie with the project, which would have to run, moderate and pay for it. An address of that kind can be offered beside the other two later.
- **The server in the client's package.** Everybody would download several times what they need, and every update would carry it.
- **Docker or `npx`.** Both stay the way to run a workspace for others ([installation](../guides/installation.md)). Neither is there on the computer of somebody who wants to look.
- **An address written into each package.** It breaks the signature, or needs one for each workspace.
- **An address in the client's own settings file that an installer writes.** It would be the person's, and an organization could not change it again. A policy can.

## Consequences

- Anyone can give a file a name. The address is therefore always on the screen before the button, and the browser, where the person signs in, shows it again.
- The project's release has to hold three more archives of about 160 to 200 MB. Without its signature the client offers none, and a build with another key offers what that key signed, at the places it was built with (`OWS_DOWNLOADS`).
- A trial on one's own computer reaches nobody else: no invitations, no mail from outside, no phone. Moving what was made there to an organization's workspace is not part of this decision.
- Workspaces that are not open say nothing. Listening to all of them needs a connection, a store and a list of notices for each, and is left for when people ask for it.
- Sessions lie in the keychain under each address. The one entry that earlier builds wrote is not read, so people sign in once more after the update.
