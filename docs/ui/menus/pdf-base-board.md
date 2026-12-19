# PDF, Smart Tables and Whiteboard menus

Google has no editor to compare these three with. On 2026-11-19 each entry was run in a headless Chrome against the development server and the result read back; entries marked ⚠ are not verified yet. The verdicts follow [the menu rule](../README.md#the-menu-rule). The File menu is the same as in [Sheets](sheets.md#file).

## PDF

The menu structure follows this application's Docs and Slides, plus the SDK's PDF tools. Defined in [pdf.ts](../../../modules/office/client/pdf.ts).

| Menu | Entry | Verdict | How, or why not | Verified |
| --- | --- | --- | --- | --- |
| File | Print | Available | `pdf.operation.print` | Opens a print iframe with rendered PDF page canvases |
| File | Import | Available (needs the workspace server) | Uploads the raw `.pdf` and converts on the server via `importBufferToSnapshot` into Drive file parts (`resourceBindings`) and a collaboration unit | Scanned-image PDFs and multi-page PDFs import and render cleanly |
| File | Download › PDF Document (.pdf) | Available (needs the workspace server) | Commits active canvas edits, flushes collaboration, and calls `exportPdfByUnitIdAsync` (or `exportPdfBySnapshotAsync` standalone) | The download starts with `%PDF-` |
| Edit | Undo, Redo | Available | Facade `undo`, `redo` | After undo the snapshot is back at the previous step's size |
| Edit | Cut, Copy, Paste | Available | `CutCommand`, `CopyCommand`, `PasteCommand` (handled by `PdfClipboardService`, allowing cross-page cut/paste) | Verified |
| Edit | Delete | Available (selection-gated) | `pdf.command.delete-selection` | Disabled when nothing is selected |
| Edit | Find and replace | Disabled | `pdf.operation.open-search` is a stub in the SDK | |
| View | Page thumbnails, Annotations, Continuous scrolling | Available | `pdf.operation.toggle-view` (checked reflects live view state) | The command succeeds |
| View | Properties panel | Available | `pdf.operation.toggle-inspector` (checked reflects live panel state) | The panel shows the selected object's line width, position and layer |
| View | Zoom | Available | `pdf.operation.set-zoom-ratio` | The command succeeds |
| View | Comments | Disabled | The SDK has no comment interface for PDF | |
| Insert | Image › Upload from computer, Image from Drive | Available | `pdf.command.insert.image` and Drive image picker; inserts fitted onto the active page (SDK does not support cursor click-to-place or cross-page dragging for images) | Inserts onto the active page |
| Insert | Text box, Paragraph, Horizontal line | Available | `PdfInsert*Command` | The snapshot grows at every step |
| Insert | List › Bulleted list, Numbered list | Available | 3×2 visual preset grids for all 12 `PdfListPresetId` values via `PdfInsertListCommand` | Inserts list with chosen preset |
| Insert | Table | Available | Interactive `TableGridPicker` panel (`11×5` up to `20×20`) calling `PdfInsertTableCommand` | Inserts table with chosen dimensions |
| Insert | Page | Available | `PdfInsertPageCommand` | Pages 1 → 2 |
| Format | Align › Left, Center, Right, Justified | Available (selection-gated) | Aligns selected text boxes (`textAnchor` + paragraph `align`; Left/Center/Right) and story-backed paragraphs, lists, and table cells (`UPDATE_PARAGRAPH_STYLE`; all four) | Verified |
| Format | Image › Rotate clockwise 90°, Rotate counter-clockwise 90°, Flip horizontally, Flip vertically | Available (image selection-gated) | `pdf.command.rotate-image-selection`, `pdf.command.flip-selection`; disabled when no editable image is selected | Verified |
| Arrange | Order › Bring forward, Send backward | Available (overlay selection-gated) | `pdf.command.arrange-selection` | Disabled when no editable overlay object is selected |
| Arrange | Flip › Flip horizontally, Flip vertically | Available (selection-gated) | `pdf.command.flip-selection` | Disabled when no editable image or overlay object is selected |
| Tools | Select, Highlight, Underline, Strikethrough, Draw | Available | `pdf.operation.set-tool-mode` (checked reflects active mode, with menu icons) | All five modes switch |
| Tools | Clear drawings on this page | Available | `pdf.command.clear-active-page-ink` | Verified |
| Tools | Notification settings | Available (needs the workspace server) | Shared `FileNotificationDialog` | |
| Tools | Accessibility | Disabled | Not in the SDK | |

Toolbar: undo, redo, print | zoom | select, highlight, underline, strikethrough, draw | text box, image, page | align.

An existing PDF opens after the workspace server has converted it. Without the server only a new blank PDF can be edited.

## Smart Tables

The SDK's Base keeps its own layout: tables, views, fields, filter, group, sort and dashboards are all in the SDK's interface. The application provides the title bar and five menus, defined in [base.ts](../../../modules/office/client/base.ts).

| Menu | Entry | Verdict | How, or why not | Verified |
| --- | --- | --- | --- | --- |
| File | New | Available | Scoped to three entries like Google Docs/Sheets/Slides: Smart table (blank), Help me create (focuses Copilot), and From a template (opens the Smart table template picker) | `tests/editors.spec.ts` |
| File | Import | Available (needs the workspace server) | `importBaseToSnapshotAsync`; takes xlsx, xls, csv, tsv | ⚠ Not verified on its own |
| File | Download › Microsoft Excel (.xlsx) | Available (needs the workspace server) | `exportBaseBySnapshotAsync` | The download is an `.xlsx` with a zip structure |
| File | Print | Disabled | The SDK has no print for Base | |
| Edit | Undo, Redo | Available | The Facade | |
| View | Comments | Available | Toggles the comments sidebar (`base.operation.open-comment-panel` / `ISidebarService.close`) and closes any open Version history overlay first; record comments are created from the record context menu and record badges | `tests/editors.spec.ts`, `tests/office-comment-mentions.spec.ts` |
| View | Watermark | Available | Univer's watermark plugin with immediate Base scene repaint across canvas views (Grid, Gallery, Kanban, Calendar, Gantt); DOM-rendered Dashboard views do not paint the canvas overlay | `tests/editors.spec.ts` |
| Tools | Create form from table / Open linked form | Available | Opens or creates a linked Form bound to the active table | |
| Tools | Notification settings | Available (needs the workspace server) | Opens per-file notification preferences (`FileNotificationDialog`) | |
| Tools | Accessibility | Disabled | Not supported by the SDK | `tests/editors.spec.ts` |

## Whiteboard

The SDK's Board keeps its canvas toolbar, with shapes and text, mind maps, tables, charts and ink. The LaTeX formula plugin is registered and not verified yet ⚠. The application provides the title bar and five menus, defined in [board.ts](../../../modules/office/client/board.ts).

| Menu | Entry | Verdict | How, or why not | Verified |
| --- | --- | --- | --- | --- |
| File | Download › Microsoft PowerPoint (.pptx) | Available (needs the workspace server) | The Server SDK's Exchange Service refuses boards, so the workspace server has its own `POST /workspace-api/export/board`, which converts with `exportToBuffer` of `exchange-node`. The current page becomes one slide | After adding a shape with text the download is `Untitled board.pptx`, and the slide has that text. An empty page says there is nothing to export |
| File | Download › PNG, JPEG | Available | `boards-print.operation.export-image` | The downloads are `Untitled board.png` and `.jpeg` |
| File | Print | Available | `boards-print.operation.print` | The command succeeds |
| Edit | Cut, Copy, Delete | Available | `board.operation.cut-selection` and the like | ⚠ |
| View | Comments | Available | `board.operation.open-comment-panel` | The comment panel opens |
| Insert | Chart | Available | `board.operation.insert.open-chart-dialog` | The chart dialog opens |
| Insert | Comment | Available | `board.operation.start-comment-placement` | The command succeeds |

An empty board has nothing to put out: the SDK then refuses the picture export, the PowerPoint export and printing, and the application says so.

The board's asset library plugin is installed and not connected: it needs asset packs from the application, and its panel is empty without them.
