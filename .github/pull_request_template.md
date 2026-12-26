<!-- Title: `<type>(<scope>): <summary>`, Conventional Commits, at most 72 characters: feat, fix, docs, test, refactor, perf, build, ci, chore or revert; the scope is the part changed. -->
<!-- The description is the handover; state facts, in English. Labels: one type, every area touched, and ui, breaking or migration when they hold. -->
<!-- The rules are in AGENTS.md, "Several agents at once" and "Pull requests, issues and labels". -->

<package id>. Part of #<issue>  <!-- or: Closes #<issue>, on the step that finishes the package -->

**Done**
<!-- The changes and their effect. For a new feature, begin with two answers.
     Whose work it makes easier: who, what they do today, what gets simpler.
     What it leaves behind, for the person or the organization: knowledge, memory, skills or flows, and how the LLMOps loop captures, evaluates and improves it. If nothing, say why. -->

**Verified by**
<!-- Commands run and their results; what could not be run, and why. -->

**Frontend evidence**
<!-- For UI changes, follow docs/ui/frontend-standards.md. Mark unrelated rows N/A. Link safe comparisons or test results and name any gaps. -->
- [ ] English and Simplified Chinese cover visible and accessible text, generated labels, errors and formatting.
- [ ] The page and the desktop client changed together, or an issue labeled `area:desktop` is linked under Not done. Admin and what only one of them has is exempt.
- [ ] Google and Slack were checked in light and dark themes, at desktop and phone widths. Include RTL and long text where relevant.
- [ ] Shared controls retain hover contrast, selection, disabled behavior, one field focus indicator, icon proportions and keyboard interaction.
- [ ] Route and in-page loading use the correct indicators. Check dialogs and previews, slow and fast responses, failure, dismissal, repeat clicks and reduced motion.

**Not done**
<!-- What the acceptance asks for and is missing, and why. -->

**The next person should know**
<!-- Traps, temporary arrangements, the next step. -->

**Requirements and scenarios**
<!-- The requirement ids implemented and the acceptance scenarios that now pass as tests. -->

- [ ] `pnpm verify` passes
- [ ] What a person can do, a program can do: capabilities, events and commands, tested through HTTP and MCP
- [ ] A change to the default client was compared with the Google product it follows, measures recorded in `docs/ui/`
- [ ] The documents are right again: the parts' READMEs and plans, the architecture's "Today", a decision for a choice with alternatives
- [ ] Everything committed is English, except translations
- [ ] The package's row in `docs/roadmap.md` says where it stands
- [ ] A change people can see has screenshots beside the Google product; a contract or data change says how callers and both databases move; a new dependency gives its license and reason
- [ ] No secret, token, license key or personal data in the text, screenshots or logs
