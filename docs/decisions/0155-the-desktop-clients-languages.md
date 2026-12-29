# 0155 The desktop client's languages come with the workspace

Date: 2026-12-29. Status: proposed. Adds to [decision 0139](0139-native-desktop-client.md) and changes its first languages, English and Chinese alone.

## Context

The page speaks 19 languages ([globalization](../design/globalization.md)), and a person or an organization chooses one for everything. The desktop client spoke two of them. Whoever had chosen another saw the client in English, beside notices, flows and messages of the server in their own language.

- The client has some 29,000 texts, those of the page's catalogs that it takes when it is built included. They take 2 MB for each language. Seventeen more would add more than 30 MB to a package that should stay near 30 MB, for people who read one of them.
- Nineteen in twenty of these texts are the page's own words, and the page has translations for them. A second set would be translated twice and drift apart.
- Translations are mended more often than the client is released, and an organization updates its workspace when it wants to.
- The first window is shown before the client knows any workspace.

## Decision

1. **English and Chinese are in the client, whole.** They are what it is written in, and what it falls back to.
2. **The first window is in the client in all 19.** It takes the first of the system's languages, and a menu at its top right changes it. These are about 140 texts, 200 KB for all languages together.
3. **The other 17 come from the workspace, after signing in.** Its page has a file for each language, `/desktop-texts/<language>.json`, of about 480 KB as it travels. What the steps of a flow are called and ask for, 200 KB more, is a file of its own, `<language>.names.json`, which is read once somebody opens Flows. The client asks for the one the person or their organization chose, keeps it on the computer for the time without a network, and asks at each start whether it changed. Choosing another in the settings fetches it first and then changes everything at once. Where that fails, the client stays as it is, says so and offers to try again.
4. **A text is bound to its English.** The file holds each text with the English it was translated from. Where the client's English is another, since the two are of different age, the client shows its English for that one text. A wrong sentence is worse than one in English.
5. **The page's translation is used wherever both say the same**, in English and in Chinese: together these two tell a verb from a state. `scripts/desktop-texts.ts` puts the files together when the page is built. What a crate takes from the page's catalogs is said once, in its `page.json`, which the crate's build and this script both go by, and `apps/desktop/texts/<language>.json` holds only what the client alone says. The names of countries and languages come from Unicode CLDR, as they do in a browser.
6. **Dates, times, numbers, sums and lists follow the language and the format region**, as on the page. `scripts/desktop-formats.ts` writes the patterns of the 19 languages from `Intl` into one table of 60 KB inside the client, with examples that a test holds the client to.
7. **An organization's own words lie over all of it**, as before.

### Alternatives

- **All languages in the package.** Simple, and works before any workspace is known. It costs a third of the package for everybody, and every mended word waits for a release and an update of each computer.
- **A package for each language.** It asks the person before they have seen anything, multiplies the packages to sign, and an organization with several languages would install several.
- **Fetching the page's own catalogs.** They hold the page's ids and twice the texts, and nothing says which of them belongs to which text of the client.
- **ICU in the client for dates and numbers.** Its data for these languages is larger than the texts, and its release would differ from the one in the server and the browser.

## Consequences

- A client that meets an older workspace, without these files, speaks English to whoever chose one of the 17, and the settings say why.
- The 17 languages wait for people who speak them, on the page as in the client. The settings name them under "Awaiting review", as the page does.
- A new text of the client is in English in the other languages until somebody translates it. `scripts/desktop-texts.test.mjs` refuses a translation that no longer fits, one that nothing asks for, and a first window that lacks a text.
- Arabic and Persian begin at the right, as on the page. GPUI 0.3 has no direction of layout, so the client says where a line begins and ends instead of left and right (`apps/desktop/ui/src/sides.rs`), and a test refuses the others. The timeline, the table, the board and the map of a project, the chart of a flow and the desk of the Workbench keep the arrangement of a language from the left.
- The tests beside the script, `apps/desktop/ui/src/{formats,tongue,texts}.rs` and `tests/desktop-texts.spec.ts` hold what is said here.
