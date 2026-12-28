# Frontend development standards

Use this checklist for every client change, including Admin contributions, editor shells, settings, dialogs, popovers, file pickers and attachment previews. It applies to each [interface pack](../design/interface.md). It supports [GLB-020 through GLB-026](../requirements-globalization.md) and [A11Y-001 through A11Y-003](../requirements-business-plus.md#accessibility-bp47).

## Before implementation

1. Identify the component and the states a person will encounter. Start with the [reference for that surface](references.md) and the nearest working example. Record measured differences and deliberate workspace choices in the relevant UI page. Never open a private account to obtain a reference without permission.
2. Use the shared [controls](../../platform/client-core/src/ui/) through their exported subpaths. Keep commands, permissions, accessible names and keyboard behavior consistent across packs. Packs own appearance and arrangement. Modules own domain behavior. Leave SDK controls inside the editor to its supported APIs.
3. Plan for long translations, narrow screens and partial data before fixing widths. Keep the primary action reachable with a keyboard or touch. Choose a test that proves the behavior through the actual page.

## The page and the desktop client

A person moves between the page and the [desktop client](../../apps/desktop/README.md) and finds the same workspace in both. A change to what one of them shows is made in the other as well, in the same pull request.

- It covers what a person sees and does: the arrangement, the icon and the words of each control, the order of menus, the states, the cards, empty places, keyboard shortcuts and default colors. The page is the reference where the two differ, unless the difference is recorded with its reason in the relevant UI page or in the client's [DESIGN.md](../../apps/desktop/DESIGN.md).
- Exempt is what only one of them has. The client opens Admin in the browser and has no phone layout, interface packs or right-to-left arrangement. The page has no window, tray, sync folder or updates of its own.
- Chat stands in three columns in the client and in two on the page ([DESIGN.md](../../apps/desktop/DESIGN.md#the-columns-and-the-messages-of-chat)). Its groups, their order of conversations and what a conversation shows are the same.
- An icon is chosen by its use. Look at the symbol that the name in `scripts/icons.mjs` stands for before using it, and give a new use a name of its own. The client takes the symbol that the page has in the same place.
- Compare both with the same workspace, person and state, in a light and a dark palette and in English and Chinese, and put the two pictures in the pull request.
- Where the other side cannot follow in the same pull request, open an issue labeled `area:desktop` that names the places, and link it under Not done. A difference without one is a defect.

## Text and regional settings

Follow the [catalog rules](../../AGENTS.md#required-i18n-structure) and [message design](../design/globalization.md#5-messages). Ship English and Simplified Chinese together, including placeholders, examples, tooltips, accessible names, progress labels, errors and recovery actions. Use stable semantic ids and complete ICU messages with matching arguments. Give generated ids a test that enumerates the real registry in both languages. Preserve user input, protocol values and identifiers inside localized examples.

Use the workspace formatters with the user's region and time zone. Preserve date-only values. Test language switching without rewriting saved data. Exercise a failed request as well as success. Check wrapping, RTL layout and IME composition when input or layout changes.

## Appearance and interaction

- Check Google and [Slack](slack/README.md) in light and dark themes. Use semantic tokens for surfaces, text, sizing, typography and motion. Follow the [color pairs](accessibility.md#text-and-background-colors-across-packs), including inside a tinted sidebar or a portal. Keep app identity colors on marks. Give actionable glyphs a contrasting control color.
- Exercise idle, hover, keyboard focus, pressed, selected, disabled and pending states. A generic hover rule must preserve a filled action's contrast and a selected control's indicator. Keep generic selectors low in specificity. Check the final computed colors after the transition. A disabled link must prevent navigation and callbacks. An in-flight command ignores repeated activation.
- Give a card and its full-size action a single hover background. Keep secondary actions distinguishable. Pair foreground and fill in every state, including nested counts and icons. Measure transparent fills over their ancestors. Inspect gradients and images on screen. Check the top edge of a tooltip where it overlaps its host, including in a native popover or modal. See the [contrast](../../tests/interface-states.spec.ts) and [stacking](../../tests/__tests__/interface-geometry.spec.ts) regressions.
- When auditing hover, trace both CSS selectors and pointer handlers. Use populated lists with previews, badges and attachments. Move over rows to reveal their actions, then hover the actions themselves. Repeat after selecting a row. Open menus and dialogs, select an option by keyboard and check its label, hint and selection indicator before and during hover. Include ancestor opacity when measuring contrast.
- Test controls with their actual combinations of classes and states. Check primary actions inside panels, close icons on inverse surfaces and search hints with suggestions open. Measure `::placeholder` separately from typed text, including its opacity, across the pack's palettes.
- Follow [control geometry and icon sizes](README.md#control-geometry-across-interface-packs). Size the hit target separately from the glyph. Center the original icon, pass one supported `size`, and prevent flex compression. Preserve its view box, optical size and stroke. Test with a long neighbor and a narrow viewport. Preserve the proportions of non-square artwork.
- Give each field one focus indicator. A composite search paints the indicator on the wrapper around the glyph and text. Suppress inner borders, shadows and outlines only inside that field. Retain focus feedback on standalone inputs and independently focusable actions. Test Tab, clearing, Escape and the empty result state.
- Use native semantics and the shared select, tab, dialog and menu behaviors. Check labels against visible text, state announcements, keyboard selection and disabled actions. A modal contains focus. Escape dismisses the front layer first and restores focus. Verify anchors, scroll boundaries and sticky controls at desktop and phone widths.
- Give a panel beside other content the [shared edge](README.md#panels-that-can-be-drawn-wider) when people may want it wider or narrower, with a limit on both sides. Check both limits, the keyboard, a narrower window, right to left, and that the text beside it keeps its place.
- Use [overlay scrollbars](README.md#overlay-scrollbars) for workspace DOM on every platform. Give the scrolling element a bounded size and native `overflow: auto` on the axes it needs. Keep the primary action outside the scrolling list with `SurfaceSidebar`. Avoid local scrollbar skins and wheel handlers that simulate scrolling. Check edge hover, drag, keyboard, touch, focus and forced colors. In a modal or popover, verify that the thumb is visible above the surface. Keep the overlay out of input fields and editable content, including during selection and IME composition.

## Waiting for content

Follow [navigation feedback](README.md#navigation-feedback) for placement, delay and motion. The shell owns route progress. Inside a page use one [LoadingBar](../../platform/client-core/src/ui/LoadingBar.tsx) per waiting region, immediately below persistent controls. Give it a localized label. Keep existing results during a refresh. A fast response must leave no flash of text or empty state.

| Waiting region | Implementation |
| --- | --- |
| Panel, Admin page, tab or a lazy component | Use the bar as the pending branch or Suspense fallback. Use `placement="list"` for an empty list that needs rows. |
| Dialog | Use `placement="dialog"` while downloading its shell, or `loadDialog` from an imperative handler. Once open, place the bar inside its body. |
| Attachment, preview or editor | Reuse [PreviewMedia](../../platform/client-core/src/ui/PreviewMedia.tsx) where applicable. Use `placement="overlay"` in a positioned stage or `createLoadingBar` for an imperative mount. Keep close and navigation available. |
| Command, transfer or background work | Give a command local busy feedback. Keep measured transfer progress, cancellation and retry. Silent preloads and decorative assets stay silent. |

Exercise a delayed response, failure, retry, dismissal and rapid switching. Remove the bar on every exit. Ignore stale results. Announce an empty result only after success. Check reduced motion and reading direction. See [Admin](../../tests/admin.spec.ts), [Office preview](../../tests/__tests__/drive-office-preview.spec.ts) and [Tasks](../../tests/todos.spec.ts).

## Verification and handover

- `pnpm check` checks catalog parity, ICU arguments, common literal text and loading placeholders, pack isolation, generated tokens and contrast pairs. `pnpm test:unit` also checks shared control usage and Material Symbol props.
- Run `pnpm test:e2e tests/interface-states.spec.ts tests/__tests__/interface-geometry.spec.ts` against the production build and add cases for the changed entry point. CI runs these with the browser suite and selects the Slack regression suite for client and pack changes. Run `pnpm verify` before handover.
- Static rules cannot determine the effective cascade, a dynamic message's meaning or whether a custom interaction feels correct. In the PR, identify the states, locales, packs and widths exercised, link safe evidence and report gaps explicitly. Keep personal data and temporary captures out of the repository.
