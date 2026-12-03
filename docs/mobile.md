# Mobile view (air/OS Mobile)

When air/OS Mobile (`MobileShell`) is running, PdfCraft's window switches to
a touch layout built with Mobile Kit (version 3;
`apps/pdfcraft-haiku/native/mobile-kit/MobileKit.h` is a copy of air/OS's
`headers/os/MobileKit.h` for older sysroots). It is a reader first, after
iBooks and the PDF readers of the early, skeuomorphic iPad: brushed-metal
bars, glossy buttons and segments, grouped tables, and the system's action
sheets and toasts. The other Crafts use the same scheme.

The session, commands, dialogs and file panels are the desktop's; only the
drawing changes. The native menu bar is hidden while mobile. Leaving the
shell puts the menu bar, tool panels, side panels, find bar, zoom, page
layout and Organize view back as they were.

## Layouts

A window narrower than 18 touch targets (810 pixels at the default
font size) gets the phone layout; wider ones the tablet layout.

| | Tablet | Phone |
| --- | --- | --- |
| Top bar | **Documents**, the title, Undo, Redo, Thumbnails, Organize, Search, Markup, View, ⋯ | **Documents**, the title, Undo, Redo, ⋯ |
| Pages | One under another, fitted to the width, a finger scrolls; an "n of m" pill | The same |
| Thumbnails | A column on the left (a tap goes to the page) | The Pages sheet: every page in a grid |
| Tools | A column on the right with **Done** | A bottom bar of Pages, Search, Markup and View segments; each opens a bottom sheet with **Done** |
| Organize | The desktop's page organiser over the window: move, rotate, insert, delete pages | Not offered |

- **Search**: a search field (the shell's keyboard comes up when it is
  tapped), Previous and Next, "n of m", and every match with its page and
  the text around it; a tap goes to the match.
- **Markup**: Highlight, Underline, Strike, Note, Text Box, Draw, Rectangle,
  Oval, Arrow, Line and Eraser as tiles, and a row of colours. With a tool
  chosen a finger's drag on the page marks it up (it no longer scrolls);
  tapping the chosen tool again goes back to reading.
- **View**: Fit Width or Fit Page, zoom − and +, Two Pages and Continuous
  switches, Rotate Left and Right.
- **⋯**: Open…, Save, Save As…, Print…, Export to Word, Text and Images,
  Document Properties…, Preferences… and Close Document (red).

### Start screen

**Documents** shows the open documents, **Open…** (the file panel), **Blank
Page** and the recent files (pages and folder). With a document open its bar
has a **Reader** back button.

## How it works

- `resources/PdfCraft.rdef` declares the support (`MOBV`).
- `native/host.cpp` and `native/mobile.h`: `BMobileKit::PrepareWindow` on
  the window; `B_MOBILE_VIEW_CHANGED` hides the menu bar, lifts the window's
  size limits and pushes `PC_MOBILE_VIEW` with `TargetSize()`;
  `pc_host_mobile_skin` passes the current skin's colours;
  `pc_host_action_sheet` opens an `ActionSheet` whose answer (or -1) comes
  back as `PC_SHEET_ANSWER`; `pc_host_toast`. While mobile the view is
  `B_INPUT_METHOD_AWARE` only while the interface has a caret (and once the
  finger is up), which brings the shell's keyboard up and down; window
  moves, resizes and full screen wait for the desktop.
- `src/shell.rs` turns the events into `PdfApp::set_touch`,
  `touch_sheet_answer` and `touch_input` calls and shows what
  `touch_requests` asks for.
- `crates/ui-egui/src/touch/` draws the layout: `chrome.rs` is the Mobile Kit
  look in egui (the same file in each Craft), `mod.rs` PdfCraft's layout.
  `app.rs` hands the window to it when it is on. Kept apart so merges from
  upstream stay easy.

## Known gaps

- No pinch: the shell sends no pinch gesture, so zoom is the View sheet's
  − and + (or Fit Width / Fit Page).
- The shell locks a mostly sideways or mostly upright drag to that axis, so
  a freehand stroke that is nearly straight comes out straight.
- The Organize view, forms, signatures and dialogs (Print, Export,
  Properties) are the desktop's, sized for a mouse. A finger's drag scrolls
  the organiser, so a page can't be dragged to a new place there.
