# Desktop client

The desktop client is the workspace as an app of its own on macOS, Windows and Linux. A person who uses it is signed in as themselves: every permission, notification and sign-in rule that holds for them in the browser holds there.

## Getting it

Go to `#/desktop` in the workspace. The page has two steps: download and install the package for the computer you are at, then open the app. The packages for other computers are below. These places lead there:

- "Download the desktop app" at the foot of the sign-in page, before you have signed in.
- "Get the desktop app" in the account menu.
- A card beside your picture on the page you start on. It comes once and does not come back in any browser after you have answered it or connected the app.

They show only on a computer the workspace has a package for.

| System | Needs | Package |
| --- | --- | --- |
| macOS | 13 Ventura or later, Apple silicon or Intel | `.dmg` |
| Windows | Windows 10 version 1903 or later | `.exe`, for the signed-in user, without administrator rights |
| Linux | glibc 2.35 or later (Ubuntu 22.04, Debian 12, Fedora 36), a desktop with Wayland or X11, and Vulkan | `.deb`, or `.tar.gz` for other distributions |

"Open the desktop app" in the second step tells the app which workspace is yours. If you are signed in on the page, the app takes over your sign-in. If you are not, it shows the workspace and you sign in there. An app started by itself may ask for the workspace's address, a domain or an IP address with or without a port: copy it from the page. It then opens the browser, where one click connects it. "Open in the desktop app" in the account menu goes the other way and opens the place on the screen.

Your sign-in is kept in your system's keychain. A Mac may ask once whether Open Workspace can read it, mostly after an update of a package that is not signed. Choose "Always Allow". The client says so if it waits for this, since the question may lie behind other windows.

Windows may ask at your first call whether networks can reach Open Workspace. Calls work whichever you choose, and while the question is still open, because the client itself opens the connection.

## Several workspaces

The menu under your picture lists the workspaces this computer knows and adds another. You stay signed in to each, and go from one to the other without signing in again. Only the workspace that is open notifies you, rings and keeps its sync folder up to date. Signing out ends the open one and leaves the others.

## A workspace on your own computer

For a quick look, choose **Quick demo**. The desktop app opens an example in the language you selected. You can explore without a download or an account. Reset or exit to discard the changes. **Connect workspace** returns to the address field. Enter the address of an existing team or choose **Create a workspace**.

**Create a workspace** is available when a signed server package is available for this version. Review the download and disk space, then choose **Download and start**.

1. The app opens the setup page on this computer. Choose a layout, name your organization and create its first administrator. Keep the setup link private.
2. Pick an [industry example](trial-and-demo.md) with a sample team or choose **Clean Slate**. You can configure models later. The offline demo never contributes data to this workspace.
3. Choose **Open in the desktop app**, check the account, organization and computer, then choose **Connect**. You can also stay in the browser. If you closed setup, open the workspace on this computer again. The server issues a new link on restart until an administrator exists.

By default the server listens on this computer only. It keeps running when you switch workspaces and stops when you quit the desktop app. **Settings › This computer** manages updates and removal. Your data stays unless you choose to delete it. Older personal workspaces still open without accounts and stop when you switch away.

### Let other computers connect

The first administrator can invite colleagues without moving the workspace. The offline demo and older personal workspaces have no network option.

1. Choose **Invite teammates** at the end of setup or **Invite new user** in Admin. You can also open **Settings › This computer › Local workspace › Team access**. **Maybe later** keeps everything local.
2. Use a trusted private network. If more than one is listed, choose the one your teammates use. **Network settings** lets you change port 3443 if another program uses it. Choose **Enable team access**. If a firewall asks, allow only the private network.
3. This computer checks the new HTTPS address. Open **Connect devices** to download the trust tool for each operating system or create a single-use QR code. Verify the certificate fingerprint with the administrator before accepting it. Check the address from a second device on the same network. A firewall, guest Wi-Fi or isolation between devices can still block the connection.
4. Use **Invite teammates** to create an invitation. An address alone grants no access. The sample colleagues and your files are unchanged. [Set up permanent access](trial-and-demo.md) for sample members you want to keep.
5. Keep this computer awake and signed in. You can quit the desktop client. After a restart open the workspace again. Turn off access before changing networks or maintaining the server. The saved adapter and subnet can match another network. If the address changes, check the new address and set up device trust again.

Use **Manage access › Turn off team access** to disconnect other devices. You can continue working on this computer.

For a service that starts before anyone signs in, turn off team access, quit the app and back up the entire `Open Workspace Local/data/team` directory. Follow the [server installation guide](installation.md) with a private copy of that directory and the same server version. Keep the original offline and verify sign-in and files before distributing a new address.

### Back up, stop or remove this server

Open **Settings › This computer › Workspace on this computer**. These controls apply only to a server installed by this desktop app. A standalone server and workspaces you joined by address are unaffected. Tell teammates before interrupting their connections.

- **Stop local server** closes the workspace and disconnects everyone. Open the workspace again to restart it with the same settings.
- **Back up workspace** stops the server and copies the workspace to a new **Open Workspace Backup** folder in the private directory you choose. Choose a different location if that name already exists. The copy contains unencrypted files and keys. Keep it outside the installation, app data and synced folders. Open the workspace again after the copy finishes.
- **Uninstall local server** removes the server program and turns off team access. By default the accounts, messages and files stay on this computer. Reinstall from the desktop app to use them again. Permanent deletion requires a separate confirmation.

To restore a backup, stop the server and quit the client. Keep the original data folder separately. With the same server version, put the contents of **Open Workspace Backup** in an empty `Open Workspace Local/data` folder for the same system user. Open the workspace and verify accounts and files before enabling team access again.

### Uninstall the desktop app

Files already downloaded to your sync folder stay on this computer. Cloud-only files stay in Drive.

- **Windows** — quit the app and use its uninstaller in Windows Settings. If a local server is installed, choose to remove it too or keep it. Silent removal keeps shared or running servers and never deletes workspace data.
- **macOS and Linux** — use **Settings › This computer › Prepare to uninstall** first. Choose which parts to keep. Once the app quits, move it to the Trash on macOS or use the package manager on Linux. Removing the application directly skips the questions and leaves the local server and data in the user profile.

If you keep a running team server it can continue serving until system sign-out or restart. Reinstall the desktop app to manage or restart it. A server installed by the desktop app does not become a system service. If removal fails, close other clients. For an older server, turn off team access first and retry.

## On an organization's computers

Install the ordinary package and say which workspace it is for. The client then begins with that address and one button to sign in. People can still enter another address, and nobody is signed in by it.

| System | Where the address stands |
| --- | --- |
| Windows, by policy | The text value `WorkspaceAddress` in `HKLM\Software\Policies\Open Workspace` or the same place under `HKCU` |
| Windows, with the installer | `Open-Workspace-setup.exe /S /WORKSPACE=https://work.example.com` |
| macOS | `WorkspaceAddress` in a configuration profile for `io.openworkspace.desktop` |
| Linux | A line `WorkspaceAddress=https://work.example.com` in `/etc/open-workspace/desktop.conf` |

Whoever downloads the client for Windows from the workspace's own server needs none of this: the server puts its address into the file's name, and the client reads it there.

## The command line

The client brings the `ows` command with it. In the client, Settings › This computer puts it where the terminal finds it. Sign it in with `ows login`: a program keeps a sign-in of its own, with the access you choose for it ([MCP and programs](mcp.md)).

## Drive in a folder of your computer

The client keeps the Drive folders you choose as ordinary files on your computer. You are offered it when you set the client up, and find it later in Drive under "This computer". It says how many files and how much room your choice takes before you press "Start syncing". In Drive's lists a sign at each file says whether it is on this computer, and the file's menu changes that.

While a folder is synced, the client shows a small sign beside the system's clock: whether all is up to date, something is on its way, or something needs you. From there you open the folder, pause, or quit. On Windows and Linux the client then goes on when you close its window, so that your files stay in step. Settings › This computer turns that off.

- **When files are downloaded** is asked once: now, so that they open without a connection, or when you open them, which saves space. You can change it for each file and folder. On Windows such files stand in Explorer like any other, with "Always keep on this device" and "Free up space" in its menu. A large one opens once all of it is here. On macOS and Linux a small file, such as `Report.pdf.indrive`, stands for one that is only in Drive: open it, and the file comes and opens.
- **When both sides change a file** you keep both. Drive's version has the name, yours is a copy beside it, and "This computer" lists what you can do. Files that you delete go to Drive's trash, and many at once are asked about first. What stands for a file, as `Report.pdf.indrive`, takes the file along only when it went to your computer's own trash. A file that a newer version replaced stays on your computer for 30 days, as long as all of them together take less than 2 GB.
- **From nearby computers**: turn on "Get files from nearby computers", and large files also come from colleagues in the same network whose computers have them, only those you both may open. An administrator can forbid this in Admin › Apps › Drive.

Protected files never come to the folder. "This computer" has a pause, and Drive's settings have the limits for downloads and uploads and the names that are left out. How files from nearby computers are kept safe: [decision 0151](../decisions/0151-files-from-nearby-computers.md).

## Agents on your computer

Codex, Claude Code, Antigravity and other agent programs on your computer can work with your assistant, under your own account with their maker. The client also knows Gemini CLI, GitHub Copilot, Cursor, OpenCode, Qwen Code, Kimi Code, CodeBuddy, Grok, goose, Droid, Kiro, Kilo Code and DeepSeek Harness. An administrator allows it first in Admin › Apps › Copilot; it is off by default.

1. Sign in to the program on your computer, as its maker describes. The client does not ask for that sign-in and never sees it. DeepSeek Harness has an API key instead, which you add in its own settings for models.
2. Open Settings › Model service and press "Look for agents" under "Agents on your computers". It lists the programs that are on this computer. Connect one, and choose the folder of the project it shall work in. There is nothing else to set up. The client asks it one short question before it is connected.
3. Either make it the source of your assistant, and choose its model, effort and speed under the box you write in. Or let your assistant hand it work, by asking for it in a conversation: "Have Codex go through the tests in my project." For that your administrator allows that work is started from elsewhere, and you tick "My assistant" under "Who can give it work" at the computer.

It works as in your own terminal: with the settings, the sign-ins, the MCP servers and the skills you have there. `git push` and `gh issue create` work as they do for you. Its own settings decide when it asks you, and a program that you set to ask nothing asks nothing here either, also when you give it work from your phone. Questions come in the conversation or among your requests.

If you want less, choose it under "What it may do": only read, or change files in its folder. Codex, Claude Code and Antigravity can be held to that; the client tries it on your computer and says so where it cannot. "When it asks me" then says whether it asks every time or only for what is outside its folder. Your administrator can have everybody asked every time. From the web or your phone you can use it while the computer is on and the client runs, where you and your administrator allowed that. You can take a permission back or remove a program from every device, also while it works. Letting it do more is possible at the computer alone.

In Chat you hand it work where you talk about it. Write `@` with your assistant's name and say who shall do it: "@Atlas have Codex find out why the export drops a cent, mend it and run the tests." Under your message you see what it does, answer what it asks and can stop it. The others see your message alone. What it found waits there as a draft, and is posted when you send it. Your words are what it does. It gets the messages they are about as well, so "do it as Lee says" works, and what others ask for on their own it does not do. Your assistant picks these messages, and the program reads on when it needs more. "Based on 8 messages" shows them to you. In a thread you go on without naming the program again. Without a program's name your assistant prepares the reply itself. Three dots beside its face say that it is at work, and open what it does. Your assistant has to be allowed in the conversation: in a group or a space its manager turns on "Let members @ their own secretary".

A command that the program asks about is shown to you in full and runs after your yes. "Allow in this conversation" lets that same command run again there without a question.

New models and new versions of a program appear in the client by themselves. Where you or your administrator chose less than your terminal, a new version of Claude Code or Antigravity may only read until your administrator allows it in Admin › Apps › Copilot, under "Versions people use". There they can also stop a version that has a fault. Both hold for everybody at once, without an update of the client.

How it works and what goes where: [decision 0152](../decisions/0152-agents-on-own-computers.md).

## Updates

The client asks the workspace it is connected to which version belongs to it, downloads that version and offers to restart. It takes an update only when it carries the signature of whoever built the client. A workspace can therefore offer an update and cannot make one.

## When the client ends unexpectedly

It writes a report on the computer and shows it at the next start. Nothing is sent before the person has seen it and chosen to. A report that is sent goes to the workspace's own server log and to the event `identity.desktop.ended`, which a flow or a subscribed address can take further.

## A workspace without the internet

A server release describes the client that belongs to it, and people download the packages where the project publishes them. To give them out from the workspace instead:

1. On a computer with the internet, download from the project's release `desktop.json`, `desktop.json.sig` and the packages your people need.
2. Put them in one folder on the server, with their names unchanged.
3. Set `WORKSPACE_DESKTOP_PACKAGES` to that folder. The server takes new files up within a minute.

A package that is not in the folder still leads to the project's address, which a network without the internet does not reach.

A browser saves the Windows installer from this folder under a name that contains the workspace's address, taken from `WORKSPACE_URL`. The file itself is the same.

## Turning it off

`identity.desktopAccess` in Admin decides whether an organization's people may use the client. Turned off, no computer can be connected, and connected ones stop at their next call. The download page then says so to people who are signed in, and nobody is shown the card. Admin › Security › Session control lists the computers of a member and ends their sessions.

## Building your own

`pnpm desktop:package` builds the package for the system it runs on. A build of your own needs a key of your own for its updates: [apps/desktop](../../apps/desktop/README.md) says how.
