# 0062 Phone layouts follow the design standard

Date: 2026-11-24. Status: accepted. Changes rule 1 of [ui/references.md](../ui/references.md#how-a-screen-is-replicated) for the phone width; the rule for the desktop width stands.

## Context

The desktop comparison uses a 1440×900 viewport. The [phone measurements](../ui/references.md#what-google-serves-to-a-phone-browser) at 390×844 on 2026-11-24 found mobile web layouts for Google Account, Admin and Drive. Several other products served a desktop page or redirected to an app listing or marketing page. Those pages provide no comparable measurements for a phone layout.

## Decision

1. **Desktop.** Compare the workspace implementation with the corresponding Google page at 1440×900 and record the measurements.
2. **On a phone the design standard decides.** A phone layout is built from the interface pack's tokens, which carry the colors, type, shapes and spacing measured on Google's desktop pages, and, where the tokens say nothing, from Material Design 3's guidance for compact windows: navigation in a modal drawer or a bar, one column, touch targets of 48px and never under 44px, dialogs that keep 16px from the edges. This is the published default that "A number is not a question" in the repository guide asks for.
3. **Google's phone page is compared where one exists, and it informs.** Today that is Google Account, the Admin console and Drive's mobile pages. Its measures are recorded in the part's page; the workspace follows them where they agree with the standard and writes down where it does not and why. A part does not take a function away because Google's phone page lacks it.
4. **What holds a phone layout.** The end-to-end tests at 390×844: no sideways scrolling, and the measures the part's page records, touch targets among them, on both databases where data is involved. They replace the side-by-side capture as the acceptance at this width.
5. **A part's page says which case it is**: compared with Google's phone page, or built to the standard because Google has none.

## Alternatives

- Keeping the rule as it was. Not possible: the page to capture does not exist for most products.
- Following Google's apps for Android or iOS. Not chosen: their measures cannot be read, only estimated from pictures, which rule 2 of the same page forbids.
- Following Google's phone pages wherever they exist, exactly. Not chosen: Drive's is older than its desktop and has no way to make or act on a file.

## Consequences

- The open "signed-in 390×844 comparison" of G2, MW1, U1, C1, A3, F1, X5 and M1 ends with the record of what Google serves. MW1, whose only open point it was, is done.
- The dark theme and the desktop pages not yet read are not touched by this decision and stay open in their packages.
