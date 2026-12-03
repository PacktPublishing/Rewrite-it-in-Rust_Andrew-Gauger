# Screenshot harness

Takes about 70 screenshots of the Cairn Systems Access database in every state worth documenting. That includes everyday screens, forms being filled in, prompts and error dialogs, reports, the design tools, sign-in, returns, manufacturer orders, and file-lock and crash failures. The results go into a browsable gallery.

## Run it

```powershell
cd ScreenshotHarness
.\Capture-CairnScreens.ps1
```

It takes about 4 minutes. Access windows open and close on screen while it runs. **Leave them alone until it finishes.** The harness never sends keystrokes, so typing in other programs is safe. The one exception is the opt-in `keystrokes` scenario, below.

Each run writes to `output\<date_time>\`:

| File | What it is |
|---|---|
| `01-main-menu.png` … | Numbered screenshots |
| `index.html` | Gallery: open it in a browser. Each shot shows a caption and, for dialogs, the exact message text and the button the harness pressed. |
| `manifest.json` | The same information as data |

If PowerShell refuses to run the script, run it once like this instead:
`powershell -ExecutionPolicy Bypass -File .\Capture-CairnScreens.ps1`

## Options

| Option | Effect |
|---|---|
| `-Database <path>` | Database to photograph. The default is `..\CairnSystems_History.accdb`. |
| `-Only 'report-*','month-end'` | Run only some scenarios, by key or group name (wildcards allowed) |
| `-SkipFailureScenarios` | Skip the locks and failures group |
| `-HideNavigationPane` | Hide Access's left-hand object list for cleaner shots |
| `-KeepPlaceholderLetterhead` | Leave Company Info's `[Street Address]` placeholders. By default, the temp copy gets a sample address so reports look finished. |
| `-ReportMonth 9/1/2026` | Month typed into the month-end and commission prompts. The default is September 2026, when many orders are still unpaid. |
| `-SharePath Cairn` | Folder name the copies appear in (see [Safety](#safety)) |
| `-NoDriveMapping` | Don't map a drive letter; title bars and error messages then show the real `%TEMP%` path |
| `-KeepTemp` | Keep the temp copies in `%TEMP%\CairnScreens\` for inspection |
| `-AllowKeystrokes` | Also run the `keystrokes` scenario, which **types into Access**. Don't touch the keyboard or mouse until the run says Done. |
| `-AllowScreenCapture` | Also run the `mfr-frozen` scenario, which **copies the screen** and **clicks the mouse**. Don't cover Access or touch the mouse for the minute it takes. |

## What it captures

| Group | Scenario keys | Shots |
|---|---|---|
| Everyday screens | `main-menu`, `customer-tabs`, `goto-dropdown`, `quote-accepted`, `order-partly-paid`, `order-closed`, `simple-forms` | Main menu; a key customer on each tab; the Go-to list open; quotes and orders in different states; products, reps, company info, an activity and a phone message |
| Extraction | `customer-duplicates` | Chapter 15: Granite Bottling and its second record (same phone, email and address), side by side in a datasheet with their Notes and order counts, then each on the Customers form |
| Filling things in | `new-quote`, `typing` | A new quote just started (number, rep, contact and tax filled in automatically), then with line items, then with the product list open; a phone message and an activity half-typed |
| Dialogs and prompts | `month-end`, `commission`, `quote-to-order`, `required-field`, `delete-confirm`, `write-conflict`, `duplicate-number` | Month-end date prompt and its result; the commission month prompt and statements; the "Create order from quote?" confirmation and the resulting order; saving without a customer; a delete confirmation; a **Write Conflict** when two users edit the same record; two users given the **same quote number**, side by side, and the second save failing with a duplicate-values error |
| Reports | `reports` | Quote and receipt print previews |
| Behind the scenes | `behind-the-scenes` | Orders table, Relationships window, a form in Design View, the VBA editor |
| Sign-in, returns and the manufacturer | `login`, `users`, `rma`, `rma-summary`, `qualified-leads`, `manufacturer`, `invoice` | The sign-in form, a wrong password, and signing in with `x' OR '1'='1` as the password; the Users screen with plain-text passwords; an RMA and its route, an RMA whose order isn't in the file, the routing query in SQL view and its results; the RMA summary report; qualified leads; Send to Manufacturer: a normal send, a dropped connection resent silently by the HTTP stack, and a dropped connection the user retries (both end with two manufacturer orders), plus the call log; an invoice, an invoice whose fixed line box drops lines, and the same order on screen |
| Where the rules live | `commission-sql`, `row-source`, `vba-doccustomerchanged`, `vba-quotetoorder`, `payment-terms` | `qryCommissionDetail` in SQL view; `frmQuotes` in Design View with the Customer combo box's Row Source on the Property Sheet's Data tab; the VBA editor at `DocCustomerChanged` and at `QuoteToOrder`; customer 194's Terms list dropped down |
| Locks and failures | `security-warning`, `exclusive-lock`, `lock-file-held`, `read-only`, `corrupt`, `crash` | Opening from an untrusted folder (security warning bar); the file held exclusively by another program ("file already in use"); a stuck `.laccdb` lock file; a read-only file; a corrupt file ("Unrecognized database format"); Access killed mid-edit, then reopened |

The **crash** scenario also records what happened in its caption: whether a stale lock file was left behind, and whether the unsaved edit survived (it doesn't).

The harness signs in as `pshah` (an admin) the way the sign-in form does, so the main menu opens straight away. The sign-in group is skipped for a database built before `AddOperationsTables`.

## The keystrokes scenario (Chapter 10)

```powershell
.\Capture-CairnScreens.ps1 -Only keystrokes -AllowKeystrokes -HideNavigationPane
```

Chapter 10 claims V2's forms behave as Access's do under the keyboard. This scenario records what Access does: on a new quote it types a line (`CS-AQ`, Tab, Tab, `12`, Tab, Tab, `5`, Enter), then tries the arrows, Esc once and twice, a discount of `5` and `5%`, Ctrl+Minus, a customer not in the list, two-digit years, Shift+Enter, Page Down, and a datasheet column's menu. After every key it captures Access and reads back which control has the focus, its text and its selection; each caption says what it read. `keystrokes-facts.txt` records Access's version, its keyboard options (Behavior entering field, Move after Enter, Arrow key behavior), how it stores Yes, and the values saved.

It sends real keys, so before each one it brings Access to the front and checks it stayed there; if another window is in front, it stops rather than type into it. It runs only with `-AllowKeystrokes`, never as part of a normal run.

## The frozen-window scenario (Chapter 11)

```powershell
.\Capture-CairnScreens.ps1 -Only mfr-frozen -AllowScreenCapture -HideNavigationPane
```

Chapter 11 opens on Access frozen by Send to Manufacturer. This scenario starts the mock manufacturer in `slow` mode (45 seconds before it answers), opens an order that hasn't been sent, and presses Send to Manufacturer from a second, hidden PowerShell, because the call blocks whoever makes it. Eight seconds in, it copies the primary screen and records two facts in the caption: whether Windows considers Access hung (`IsHungAppWindow`), and every window title containing "(Not Responding)". When the manufacturer answers, a dialog watcher clicks OK on Access's "accepted" message.

It then takes two more shots of what a rep sees on trying to use the frozen window. These are only taken if Windows has marked Access hung, and they **need you at the mouse**. While the window in front is hung, Windows ignores mouse input sent by a program: `SetCursorPos` fails and `mouse_event` moves nothing (tested 2026-11-03). So when the console prints **NOW**, about 8 seconds in:

1. Click once on the empty area to the right of the order. `mfr-frozen-clicked` is taken 2 seconds after your click.
2. Click the X at the top right. Windows asks whether to close the program, and `mfr-frozen-close` is taken when that box appears.

Don't click either button in that box. Windows takes it down by itself when Access responds, and the scenario presses Wait only if it's still up afterwards. A screen copy leaves out the cursor, so the scenario draws it in where it was and names it in the caption (busy, arrow and so on). (Added on the Windows machine, 2026-11-03, because the plain shot didn't look frozen.)

A hung window can't draw itself into a screenshot the way the other scenarios capture windows, so this one copies the screen. That's why it's opt-in: whatever covers Access ends up in the shot. Close other Access windows first, since the second PowerShell finds Access through the Running Object Table and takes the first one registered.

## Safety

- It works only on **copies** in `%TEMP%\CairnScreens\<date_time>\`. The database you point it at is only read, never opened in Access or changed. The copies are deleted at the end unless you pass `-KeepTemp`.
- So screenshots don't reveal your user folder, each copy is shown through a temporary drive letter (`subst`, usually `S:`), for example `S:\Cairn\CairnSystems_History.accdb`. The letter is removed at the end of the run. If a run is interrupted and the drive is left behind, remove it with `subst S: /d`.
- It closes only the Access processes it started itself. Any Access window you already have open is left alone.
- The manufacturer scenario starts the mock manufacturer API (`..\MockManufacturer`) on port 8765 and stops it afterwards. If something is already using that port (for example, the mock running in its own window), that scenario fails with a note instead of talking to it.
- The copies are opened with their code enabled, because the forms need it. The exceptions are the security-warning, exclusive-lock and corrupt-file scenarios, which open a copy the way a double-click would.

## How it works

| File | Role |
|---|---|
| `Capture-CairnScreens.ps1` | Drives Access through automation, runs the scenarios and builds the gallery. Scenarios are listed in `$Scenarios`; add one by copying an entry. |
| `DialogWatcher.ps1` | A helper process. Some actions block Access with a dialog until it's answered, such as a parameter prompt, a confirmation or a lock error. The watcher waits for the dialog, takes the screenshot, fills in any text and presses the requested button. It handles both classic Windows dialogs and Office's newer ones, through UI Automation. |
| `CairnWin32.ps1` | Shared Windows code: finds a process's windows and captures them into one image, even if other windows cover them. |

Inside a scenario:
- `Snap 'name' 'Title' 'Description'` captures what Access shows now.
- `Snap-Dialog 'name' 'Title' 'Description' -Trigger { … } -Actions 'text:9/1/2026;click:OK'` runs something that opens a dialog, and captures and answers the dialog. `-TextLike '*Try again*'` waits for a dialog with that message, and `-Also @(@{Name=…; TextLike=…; Actions=…})` captures further dialogs that follow the first.
- `Snap-Module 'name' 'Title' 'Description' 'Module' 'Procedure'` captures the VBA editor scrolled to one procedure.
- `Select-PropertyTab 'Data'` switches the open Property Sheet to a tab by messaging its tab control, not by sending keys. The `row-source` scenario also widens the sheet for its shot and then puts back the width you had, because Access remembers it.
- `Wait-SqlText` waits until the SQL view editor has drawn its text. The first time in a session, that can take longer than a fixed delay allows.

Requirements: Windows with Microsoft Access 2016 or later and Windows PowerShell 5.1.
