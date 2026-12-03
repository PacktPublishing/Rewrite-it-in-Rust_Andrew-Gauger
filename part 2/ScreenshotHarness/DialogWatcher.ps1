# Runs as a separate process while the harness makes a call that pops up a
# dialog and blocks (a parameter prompt, a MsgBox, a lock error...).
# Waits for the dialog, captures the screen, then answers it.
#
# Handles classic Windows dialogs (#32770) and Office's newer dialogs
# (NUIDialog, used for errors when a database is opened) via UI Automation.
#
#   -Actions   semicolon list, applied in order:
#                text:<value>     type <value> into the dialog's first text box
#                click:<caption>  press the button with that caption (e.g. OK, Yes, Drop Changes)
#   Writes <Out>.json describing what it found.

param(
    [Parameter(Mandatory)] [uint32]$ProcessId,
    [Parameter(Mandatory)] [string]$Out,
    [string]$Actions = 'click:OK',
    [string]$TitleLike = '*',
    [string]$TextLike = '*',        # only a dialog whose message matches (for a second dialog in a row)
    [int]$TimeoutSec = 40,
    [int]$SettleMs = 900
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'CairnWin32.ps1')
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$UIA = [System.Windows.Automation.AutomationElement]
$CT = [System.Windows.Automation.ControlType]

function Get-UiaParts([IntPtr]$h) {
    # all named elements of the dialog: texts, buttons, edits
    $el = $UIA::FromHandle($h)
    $el.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
}

$result = [ordered]@{ found = $false; title = $null; class = $null; text = @(); buttons = @(); actions = @(); captured = $false; skipped = @() }
$deadline = (Get-Date).AddSeconds($TimeoutSec)
$dlg = $null
while ((Get-Date) -lt $deadline -and -not $dlg) {
    foreach ($c in (Get-DialogWindows -ProcessId $ProcessId | Where-Object { $_.Class -in '#32770', 'NUIDialog' -and $_.Title -like $TitleLike })) {
        $msg = ([CairnWin]::Children($c.Handle) | ForEach-Object { [CairnWin]::Text($_) }) -join ' '
        if ($TextLike -eq '*' -or $msg -like $TextLike) { $dlg = $c; break }
        if ($result.skipped -notcontains $msg) { $result.skipped += $msg }
    }
    if (-not $dlg) { Start-Sleep -Milliseconds 250 }
}

if ($dlg) {
    $result.found = $true; $result.title = $dlg.Title; $result.class = $dlg.Class
    Start-Sleep -Milliseconds $SettleMs
    $parts = @()
    try { $parts = @(Get-UiaParts $dlg.Handle) } catch {}
    foreach ($e in $parts) {
        $name = $e.Current.Name
        if (-not $name) { continue }
        if ($e.Current.ControlType -eq $CT::Button) { if ($name -notin 'Close', 'Help') { $result.buttons += ($name -replace '&', '') } }
        elseif ($e.Current.ControlType -eq $CT::Text -and $name -ne $dlg.Title) { $result.text += $name }
    }
    $kids = [CairnWin]::Children($dlg.Handle)
    if ($result.text.Count -eq 0 -and $result.buttons.Count -eq 0) {
        # classic dialogs: read the Win32 controls directly
        foreach ($k in $kids) {
            $c = [CairnWin]::Class($k); $t = [CairnWin]::Text($k)
            if ($c -eq 'Button') { if ($t) { $result.buttons += ($t -replace '&', '') } }
            elseif ($t -and $t -ne 'DAL=on') { $result.text += $t }
        }
    }

    # Text first so the capture shows what was typed, then the capture, then the clicks
    $clicks = @()
    foreach ($a in ($Actions -split ';' | Where-Object { $_ })) {
        if ($a -like 'text:*') {
            $value = $a.Substring(5)
            $edit = $kids | Where-Object { [CairnWin]::Class($_) -match 'Edit' } | Select-Object -First 1
            if ($edit) { [CairnWin]::SetText($edit, $value); $result.actions += $a }
            else {
                $uedit = $parts | Where-Object { $_.Current.ControlType -eq $CT::Edit } | Select-Object -First 1
                if ($uedit) { $uedit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($value); $result.actions += $a }
                else { $result.actions += "$a (no text box)" }
            }
        } elseif ($a -like 'click:*') { $clicks += $a.Substring(6) }
    }
    Start-Sleep -Milliseconds 300
    $result.captured = Save-ProcessWindows -ProcessId $ProcessId -Path $Out

    foreach ($label in $clicks) {
        $btn = $kids | Where-Object { [CairnWin]::Class($_) -eq 'Button' -and (([CairnWin]::Text($_) -replace '&', '') -eq $label) } | Select-Object -First 1
        $ubtn = $parts | Where-Object { $_.Current.ControlType -eq $CT::Button -and ($_.Current.Name -replace '&', '') -eq $label } | Select-Object -First 1
        if ($btn) {
            [CairnWin]::Click($btn); $result.actions += "click:$label"
        } elseif ($ubtn) {
            try { $ubtn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); $result.actions += "click:$label" }
            catch { $result.actions += "click:$label failed ($($_.Exception.Message))" }
        } else {
            # fall back to the dialog's default command (OK = 1, Yes = 6)
            $id = if ($label -eq 'Yes') { 6 } else { 1 }
            [CairnWin]::Command($dlg.Handle, $id); $result.actions += "command:$id (no '$label' button)"
        }
        Start-Sleep -Milliseconds 400
    }
}

$result | ConvertTo-Json -Depth 3 | Set-Content -Path "$Out.json" -Encoding UTF8
