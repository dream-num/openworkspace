# Installing one server

The build starts with the repository's registered API and command-line entry points. It compiles their production imports, resolves workspace package exports to relative JavaScript paths, and records the reached third-party packages as npm dependencies. It copies the production web build, including embedded entry points, workflow schema and MCP skills beside the runtime. The installed process starts from these package paths regardless of its working directory.

The launcher provides defaults to the existing configuration service. The service selects SQLite, opens the chosen data directory and creates its normal secret key. Explicit environment and deployment settings continue to apply. An installation contains the source package version and its matching browser assets.

The official headless factory has a type-only dependency on the optional cover renderer. A consuming npm application does not inherit the workspace’s pnpm override. The tarball therefore bundles the pinned factory code and its Markdown facade together, preserving their original release metadata, applies that same single dependency removal to its staged manifest, and resolves its remaining SDK dependencies through npm.

## The first start (FR1)

`openworkspace start` asks the installer's choices on a data directory it has not set up, or takes them from `--features`, `--yes` and `--answers FILE`, then starts the server with accounts of the workspace's own on the loopback address and the modules of the chosen features, and prints the set-up link ([apps/cli/DESIGN.md](../cli/DESIGN.md), "The installer's choices"). The installation console of N0, a link that signed in a local administrator without an account, is what `WORKSPACE_AUTH=local` with `--login-link` still starts.

## On one's own computer (DT9)

**Status.** Built, and tried from the archive on macOS ARM64. The [plan](PLAN.md) says what is still to be tried.

The desktop client starts `runtime/node start.mjs` from an archive and reads one JSON sign in each line of its output. The contract is `LocalManifest` and `LocalSign` in [desktop.ts](../../platform/core/src/desktop.ts). The launcher, `bin/local.mjs`, gives the server's ordinary configuration its settings and starts it as `apps/api` does: SQLite, documents in the same process, every built feature and a loopback address. It removes the settings of another workspace from its environment first.

In the folder the client names, which only its person can read:

| Path | Holds |
| --- | --- |
| `team/` | An installation with accounts, created with `--accounts` |
| `workspace/` | A legacy installation without accounts |
| `local.json` | The version that last started it, and whether it was ever ready |
| `server.log`, `server.log.1` | The server's log, 4 MB each at most |
| `lock` | Held while a start uses the folder |
| `tmp/`, `cache/` | Temporary files, and compiled code that makes the next start faster |

A start goes in this order, and each step decides what a failure is called:

1. It takes the lock. A second start on the folder ends with `data`.
2. It tries the port. One that something listens on ends the start with `port`.
3. It compares the version in `local.json` and the migrations in the database with its own. What a newer version wrote ends with `data`, before anything is changed.
4. A personal workspace that was never ready is removed and made anew. An interrupted first start, or half of a sample company, leaves nothing behind.
5. It starts the server and asks it for the page and the API.
6. With `--sample`, a new workspace gets the sample company `simulated-company` in the person's language.
7. For an accounts workspace, it takes the first administrator token from the normal startup notes. Only the private ready message carries it to the client. Later starts use ordinary sign-in. The data directory determines the mode even if the launcher is reinstalled. A conflict between both folders stops startup.

A deployment administrator may open a second, private-network HTTPS listener after setup. The host checks its certificate and readiness before saving the adapter, address, subnet and port. Only matching local interfaces can resume it. The backend and desktop sign-in stay on loopback. Only links for teammates use the network address. Turning it off closes the listener and pending certificate transfer. No session moves between browsers.

A shared host keeps the folder lock after standard input ends. A later launcher checks the version, address and private IPC handshake, then holds a connection instead of opening the database again. This lasts for the signed-in user's session. There is no system service. Without sharing or a connected client, the server shuts down. The detached host also checks for a stop request in its private folder every three seconds, only while no client is attached. The request names the current instance and is ignored after restart. Shutdown has eight seconds to drain. The desktop waits for the exclusive folder lock before maintenance.

Without accounts, the address is what tells the person's requests from others'. Such a server on the loopback address answers only under its own addresses (`apps/api/src/door.ts`), and takes changes and live connections only from its own pages, as every installation does.

Univer counts the files a computer converts, for its license, in the system's folder for application data. This is the only thing written outside the client's folder.

### The archive

`scripts/local-package.ts` bundles the server package's code into a few files. Workers, the program that prepares Office documents in a process of its own, and the files that code reads keep their places beside it. The packages whose native code or WebAssembly is found by name stay in `node_modules`, for this system alone. The page is the one of `pnpm build`. Files are sorted, without dates and owners, so that the same input gives the same archive. A link, or a file outside the archive's folder, stops the script.

On macOS ARM64 it has 162 MB, and 478 MB in 4,462 files unpacked. The page takes 58 MB of the archive, native code 39, Node.js 39 and the server's own code 25. On an Apple computer that was busy with other work, the first start with the sample company took 9 to 12 seconds and later ones 2 to 4 (December 29, 2026).

Neither Univer nor SQLite's driver has native code for Windows on ARM. The archive for it is the one for x64, which that system runs.

Covers and PDF export need the [cover service](../../docs/guides/installation.md#running-it-in-a-container), as in any installation.

## Acceptance

- Build a tarball from a source archive, then install it into a fresh prefix using Node 24 and npm. Run from an unrelated directory. Request the page, its referenced scripts and the readiness endpoint. Restart with the same data directory and verify stored application data and its secret key.
- Run the same installed program with a PostgreSQL configuration and verify normal Drive persistence over HTTP.
- Exercise a one-use first-administrator link, including the second attempt and a restarted process. Check generated service definitions with isolated deployment paths and a service-manager fixture. CL-13 additionally needs N1 and N2.

## Native installation and HTTPS (BP1, proposed)

The [native installation requirements](../../docs/requirements-native-installation.md) describe the target. The npm server, its install checks and the existing systemd and launchd service definitions supply the common application payload. Each native package stages this payload with its matching Node runtime, installs a platform-native service, and leaves its data directory outside the versioned application files. Each target needs a clean install and a retained-data upgrade drill. The build must check the actual OS/architecture support of any bundled media worker before advertising it.

The operator can use an existing HTTPS front end, obtain a public certificate by DNS validation or enroll local devices. The launcher enables the LAN listener without writing a guessed `WORKSPACE_URL`. [Server core](../../docs/decisions/0134-workspace-address.md) selects the primary address and keeps the enrolled listener available when the primary address is a public domain. For the public certificate, use a staging authority for qualification and limit DNS credentials to the verification record. Rotate the key and chain together and verify the new listener before retiring the previous pair. The existing gateway accepts the two certificate file settings documented in [the installation guide](../../docs/guides/installation.md). [ACME DNS validation](https://www.rfc-editor.org/rfc/rfc8555#section-8.4)

For local enrollment, keep issuing keys on the installation. Serve only public certificate material to the phone. Show the certificate fingerprint through the trusted installer so that the operator can verify it on the device. Explicit server names and individual IP addresses bound issuance; qualify how each OS and browser enforces the restriction, including its treatment of trust anchors. Leave local trust unavailable on a platform where that boundary cannot be guaranteed. The cluster's inter-node credentials have a separate purpose and lifecycle. [X.509 name constraints](https://www.rfc-editor.org/rfc/rfc5280#section-4.2.1.10)

The first-run page can read the browser's own secure-context verdict locally. This also covers a loopback installation behind HTTP or a page embedded by another origin. This observation needs no server capability, permission request or device enumeration. A secure page still follows the browser's ordinary device permission flow when someone starts a call. [Secure Contexts](https://www.w3.org/TR/secure-contexts/) and [Media Capture and Streams](https://www.w3.org/TR/mediacapture-streams/)

### Private LAN firewall rules

A deployment administrator may run a separate firewall monitor on a Linux host already managed by firewalld. It identifies the local interface and bounded IPv4 subnet from the enrolled HTTPS address. Its TCP rule requires a live readiness response over TLS under the installation's public root. The optional local media process must answer its signed control call using the enrolled identity. Only the UDP port or range the media engine actually reports is eligible. The media control port, ordinary HTTP backend and remote media services have no local firewall rule.

The monitor owns temporary runtime rules on the interface's existing exclusive, non-default zone. It checks for other interfaces and source bindings each time it reconciles. An ambiguous zone cannot receive rules. It withdraws its rules when an endpoint becomes unavailable, its interface changes, or the monitor stops. Native firewalld timeouts cover an abrupt process exit. Existing zones, permanent configuration and operator rules keep their own lifecycle. NIT-03 qualifies this on a disposable host.

The installed monitor selects the host's active firewall. An operator may name the backend explicitly when several tools are present. UFW uses timed matches appended after the operator's rules in its active input chain, without persisting changes to UFW's files. Windows Firewall uses exact inbound rule identities, the adapter and private/domain profiles, with independent expiration registered before admission. On macOS, PF uses a distinct runtime child of an operator-selected filtering anchor. It never loads a main ruleset on the operator's behalf. Each backend withdraws the old selection before admitting a changed endpoint and keeps unrelated rules.
