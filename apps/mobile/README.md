# Phone and tablet clients

The workspace as an application on iPhone, iPad, Android phones and Android tablets. The interface is native on each system, and Univer's mobile interface draws the content of documents.

| | |
| --- | --- |
| Work packages | MB1 to MB12, in the [roadmap](../../docs/roadmap.md#the-phone-and-tablet-clients) |
| Read first | [Decision 0159](../../docs/decisions/0159-native-phone-and-tablet-clients.md), [the design](../../docs/design/mobile.md) |
| Depends on | The server's published protocols at run time; the token files of `interfaces/` and the message catalogs when it is built. No package of the page or the server |
| Today | The design and the plan. No client can be installed yet. On a phone people use the [page](../../docs/design/clients.md#1-form-factors-in-the-page) |

## Owns

- The two clients, their extensions and widgets, and what both share without an interface
- The session in the system's keychain, and the store on the device
- Their builds and their own workflow

## Offers to others

- The links of a workspace open in the client, where the deployment names it (`WORKSPACE_APPLE_APPS`, `WORKSPACE_ANDROID_APPS`)

## Rules

The rules for writing in this part are in [AGENTS.md](AGENTS.md).

## Plan

| Step | Delivers | State |
| --- | --- | --- |
| MB1.1 | The decision, the design and the packages | in progress |
| MB1.2 | Drawings of the shell, Chat and a sheet on a phone and a tablet | planned |
| MB1.3 | The two projects with a first page, and the workflow that builds and tests them | planned |

Set a step's state here when it is merged (`planned`, `in progress`, `done`), and keep the "Today" line true.
