<#
.SYNOPSIS
    Takes screenshots of the Cairn Systems Access database in every state worth
    documenting: everyday screens, forms being filled in, prompts and errors,
    reports, design tools, and file-lock / crash failures.

.DESCRIPTION
    Works only on throw-away copies in %TEMP%\CairnScreens - the database you
    point it at is never opened or changed. Each run writes numbered PNGs, a
    manifest.json and an index.html gallery to output\<timestamp>\.

    Access windows appear on screen while it runs (about 3-4 minutes). It never
    sends keystrokes, so typing elsewhere is safe; just leave the Access windows alone.
    The one exception is the 'keystrokes' scenario (Chapter 10), which types into
    Access to record what each key does. It runs only with -AllowKeystrokes, and
    then you must not touch the keyboard or mouse until it finishes.
    The 'mfr-frozen' scenario (Chapter 11) copies Access's frozen window from the
    screen. It runs only with -AllowScreenCapture, and then nothing may cover
    Access for the 30 seconds it takes.

.EXAMPLE
    .\Capture-CairnScreens.ps1
.EXAMPLE
    .\Capture-CairnScreens.ps1 -Only 'report-*','month-end'
.EXAMPLE
    .\Capture-CairnScreens.ps1 -SkipFailureScenarios -HideNavigationPane
.EXAMPLE
    .\Capture-CairnScreens.ps1 -Only keystrokes -AllowKeystrokes -HideNavigationPane
.EXAMPLE
    .\Capture-CairnScreens.ps1 -Only mfr-frozen -AllowScreenCapture -HideNavigationPane
#>
[CmdletBinding()]
param(
    [string]$Database = (Join-Path $PSScriptRoot '..\CairnSystems_History.accdb'),
    [string]$OutputRoot = (Join-Path $PSScriptRoot 'output'),
    [string[]]$Only = @('*'),             # scenario keys or group names (wildcards ok)
    [switch]$SkipFailureScenarios,        # skip the lock / corrupt / crash group
    [switch]$HideNavigationPane,
    [switch]$KeepPlaceholderLetterhead,   # leave CompanyInfo's [Street Address] placeholders
    [string]$ReportMonth = '9/1/2026',    # any date in the month for the month-end and commission shots
    [string]$SharePath = 'Cairn',         # folder the copies appear in, e.g. S:\Cairn\...
    [switch]$NoDriveMapping,              # show the real %TEMP% paths instead of a mapped drive
    [switch]$KeepTemp,                    # keep the temp copies for inspection
    [switch]$AllowKeystrokes,             # run the 'keystrokes' scenario, which types into Access
    [switch]$AllowScreenCapture           # run the 'mfr-frozen' scenario, which copies the screen
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'CairnWin32.ps1')
Add-Type -AssemblyName System.Windows.Forms

$Database = (Resolve-Path $Database).Path
$stamp = Get-Date -Format 'yyyy-MM-dd_HHmmss'
$OutDir = Join-Path $OutputRoot $stamp
$WorkDir = Join-Path $env:TEMP "CairnScreens\$stamp"
New-Item -ItemType Directory -Force $OutDir, $WorkDir | Out-Null
$MsAccess = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\MSACCESS.EXE').'(default)'

$Results = New-Object System.Collections.Generic.List[object]
$StartedPids = New-Object System.Collections.Generic.List[int]
$script:Shot = 0
$script:Group = ''
$script:a = $null
$script:AccPid = 0
$script:Drive = $null
$script:Deferred = @()
$script:MockPid = 0
$MonthName = ([datetime]::Parse($ReportMonth, [Globalization.CultureInfo]'en-US')).ToString('MMMM yyyy', [Globalization.CultureInfo]'en-US')

#------------------------------------------------------------------------------
#  Helpers
#------------------------------------------------------------------------------
function Write-Step([string]$text) { Write-Host ("  {0,-34} " -f $text) -NoNewline }

# Each copy gets its own folder, mapped (subst) to a spare drive letter so title
# bars and error messages show e.g. S:\Cairn\CairnSystems_History.accdb rather
# than a path under the user's profile. Remapped per copy; removed at the end.
function New-WorkCopy([string]$name) {
    $root = Join-Path $WorkDir $name
    $dir = Join-Path $root $SharePath
    New-Item -ItemType Directory -Force $dir | Out-Null
    $leaf = Split-Path $Database -Leaf
    Copy-Item $Database (Join-Path $dir $leaf)
    if ($NoDriveMapping) { return (Join-Path $dir $leaf) }
    Dismount-WorkDrive
    if (-not $script:Drive) {
        $used = [IO.DriveInfo]::GetDrives() | ForEach-Object { $_.Name.Substring(0, 1).ToUpper() }
        $script:Drive = 'S', 'P', 'Q', 'R', 'T', 'W', 'X' | Where-Object { $_ -notin $used } | Select-Object -First 1
        if (-not $script:Drive) { throw 'No free drive letter for the share mapping; rerun with -NoDriveMapping.' }
    }
    subst.exe "$($script:Drive):" $root
    if ($LASTEXITCODE -ne 0) { throw "subst $($script:Drive): failed" }
    $script:Mapped = $true
    "$($script:Drive):\$SharePath\$leaf"
}

function Dismount-WorkDrive {
    if ($script:Mapped) { subst.exe "$($script:Drive):" /d | Out-Null; $script:Mapped = $false }
}

function Next-ShotPath([string]$name) {
    $script:Shot++
    Join-Path $OutDir ('{0:00}-{1}.png' -f $script:Shot, $name)
}

function Add-Result {
    param($Name, $Title, $Description, $Path, [bool]$Ok, $Dialog = $null, $Note = $null)
    $Results.Add([pscustomobject]@{
        File = if ($Ok) { Split-Path $Path -Leaf } else { $null }
        Name = $Name; Title = $Title; Group = $script:Group; Description = $Description
        Ok = $Ok; DialogTitle = $Dialog.title; DialogText = ($Dialog.text | Where-Object { $_ -ne 'DAL=on' }) -join ' '
        DialogButtons = ($Dialog.buttons -join ' / '); Actions = ($Dialog.actions -join ', '); Note = $Note
    })
    if ($Ok) { Write-Host 'ok' -ForegroundColor Green } else { Write-Host "not captured $(if ($Note) { "- $Note" })" -ForegroundColor Yellow }
}

# Capture whatever the Access process is showing right now
function Snap {
    param([string]$Name, [string]$Title, [string]$Description, [int[]]$ProcessId = @($script:AccPid), [int]$WaitMs = 1300, [string]$Note)
    Write-Step $Name
    Start-Sleep -Milliseconds $WaitMs
    $path = Next-ShotPath $Name
    $ok = $false
    try { $ok = Save-ProcessWindows -ProcessId $ProcessId -Path $path } catch { $Note = $_.Exception.Message }
    Add-Result $Name $Title $Description $path $ok $null $Note
}

function Start-Watcher([int]$ProcessId, [string]$Path, [string]$Actions, [string]$TextLike, [int]$TimeoutSec) {
    $argLine = "-NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot\DialogWatcher.ps1`" -ProcessId $ProcessId -Out `"$Path`" " +
               "-Actions `"$Actions`" -TextLike `"$TextLike`" -TimeoutSec $TimeoutSec"
    Start-Process powershell -WindowStyle Hidden -PassThru -ArgumentList $argLine
}

function Read-WatcherResult([string]$Path) {
    if (-not (Test-Path "$Path.json")) { return $null }
    $info = Get-Content "$Path.json" -Raw | ConvertFrom-Json
    Remove-Item "$Path.json"
    $info
}

# Run something that pops up a blocking dialog; a watcher process captures and answers it.
# -Also: further dialogs that follow the first one, each @{Name; Title; Description; TextLike; Actions}
function Snap-Dialog {
    param([string]$Name, [string]$Title, [string]$Description, [scriptblock]$Trigger = {},
          [string]$Actions = 'click:OK', [int]$ProcessId = $script:AccPid, [int]$TimeoutSec = 40,
          [string]$TextLike = '*', [hashtable[]]$Also = @(),
          [switch]$Optional)   # Optional: no dialog is a valid outcome, so don't record a miss
    Write-Step $Name
    $path = Next-ShotPath $Name
    $w = Start-Watcher $ProcessId $path $Actions $TextLike $TimeoutSec
    $extra = @()
    foreach ($x in $Also) {
        $xp = Next-ShotPath $x.Name
        $extra += , @($x, $xp, (Start-Watcher $ProcessId $xp $x.Actions $x.TextLike $TimeoutSec))
    }
    $note = $null
    try { & $Trigger } catch { $note = "Access reported: " + $_.Exception.Message }
    [void]$w.WaitForExit(($TimeoutSec + 15) * 1000)
    $info = Read-WatcherResult $path
    foreach ($e in $extra) {
        [void]$e[2].WaitForExit(($TimeoutSec + 15) * 1000)
        $xi = Read-WatcherResult $e[1]
        $xok = [bool]($xi -and $xi.found -and $xi.captured)
        $script:Deferred += , @($e[0], $e[1], $xi, $xok)
    }
    $ok = [bool]($info -and $info.found -and $info.captured)
    if (-not $ok -and $Optional -and -not ($info -and $info.found)) {
        Write-Host 'no dialog' -ForegroundColor DarkGray
        $script:Shot--
        return $info
    }
    if ($ok) { $note = $null }       # the automation error just repeats the captured dialog
    elseif (-not $note) { $note = 'no dialog appeared' }
    Add-Result $Name $Title $Description $path $ok $info $note
    foreach ($d in $script:Deferred) {
        Write-Step $d[0].Name
        Add-Result $d[0].Name $d[0].Title $d[0].Description $d[1] $d[3] $d[2] $(if (-not $d[3]) { 'no dialog appeared' })
    }
    $script:Deferred = @()
    return $info
}

function Q1([string]$sql) {
    $rs = $script:a.CurrentDb().OpenRecordset($sql, 4)
    $v = if ($rs.EOF) { $null } else { $rs.Fields.Item(0).Value }
    $rs.Close()
    $v
}

function Start-AccessSession([string]$path) {
    $acc = New-Object -ComObject Access.Application
    $acc.AutomationSecurity = 1          # run the database's code (it is our own temp copy)
    $acc.OpenCurrentDatabase($path)
    $acc.Visible = $true
    $acc.UserControl = $true         # behave like a user session: show confirmations and save errors
    $h = [IntPtr]$acc.hWndAccessApp()
    [void][CairnWin]::ShowWindow($h, 3)  # maximize
    $script:AccPid = [int][CairnWin]::ProcessOf($h)
    $StartedPids.Add($script:AccPid)
    if ($HideNavigationPane) {
        try { $acc.DoCmd.SelectObject(0, '', $true); $acc.DoCmd.RunCommand(2) } catch {}   # acCmdWindowHide
    }
    $script:a = $acc
    Sign-In 'pshah'
}

# Sign in the way frmLogin does (TempVars) and close the start-up sign-in form.
# Databases without the Users table have no sign-in; nothing to do there.
function Sign-In([string]$user) {
    $acc = $script:a
    try {
        $rs = $acc.CurrentDb().OpenRecordset("SELECT UserID, UserName, RepID, IsAdmin FROM Users WHERE UserName='$user'", 4)
        if (-not $rs.EOF) { foreach ($f in 'UserID', 'UserName', 'RepID', 'IsAdmin') { [void]$acc.TempVars.Add($f, $rs.Fields.Item($f).Value) } }
        $rs.Close()
    } catch {}
    try { Close-All } catch {}
}

# The mock manufacturer API (MockManufacturer\Start-MockManufacturer.ps1) on port 8765,
# which is where CompanyInfo.ManufacturerApiUrl points
$MockScript = Join-Path $PSScriptRoot '..\MockManufacturer\Start-MockManufacturer.ps1'
function Test-Mock { try { Invoke-RestMethod http://localhost:8765/health -TimeoutSec 2 | Out-Null; $true } catch { $false } }
function Start-Mock([string]$ledger, [string]$extraArgs = '') {
    if (Test-Mock) { throw 'something is already listening on port 8765 (is the mock manufacturer already running?)' }
    $p = Start-Process powershell -WindowStyle Hidden -PassThru -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$MockScript`" -Ledger `"$ledger`" $extraArgs"
    $script:MockPid = $p.Id
    for ($i = 0; $i -lt 20; $i++) { if (Test-Mock) { return }; Start-Sleep -Milliseconds 500 }
    throw 'the mock manufacturer API did not start'
}
function Stop-Mock {
    if (-not $script:MockPid) { return }
    try { Invoke-RestMethod -Method Post 'http://localhost:8765/control?mode=stop' -TimeoutSec 3 | Out-Null } catch {}
    Start-Sleep -Seconds 1
    Stop-Process -Id $script:MockPid -Force -ErrorAction SilentlyContinue
    $script:MockPid = 0
}

function Stop-AccessSession {
    if (-not $script:a) { return }
    try { Close-All } catch {}
    try { $script:a.CloseCurrentDatabase() } catch {}
    try { $script:a.Quit() } catch {}
    try { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($script:a) } catch {}
    $script:a = $null
    Start-Sleep -Seconds 2
    Stop-OurProcess $script:AccPid
}

function Stop-OurProcess([int]$id) {
    # only ever stops processes this run started
    if ($id -and $StartedPids.Contains($id)) {
        $p = Get-Process -Id $id -ErrorAction SilentlyContinue
        if ($p) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 800 }
    }
}

function Close-All {
    $acc = $script:a
    for ($i = $acc.Reports.Count - 1; $i -ge 0; $i--) { try { $acc.DoCmd.Close(3, $acc.Reports.Item($i).Name, 2) } catch {} }
    for ($i = $acc.Forms.Count - 1; $i -ge 0; $i--) {
        $f = $acc.Forms.Item($i)
        try { if ($f.Dirty) { $f.Undo() } } catch {}
        try { $acc.DoCmd.Close(2, $f.Name, 2) } catch {}
    }
    foreach ($t in $acc.CurrentData.AllTables) { if ($t.IsLoaded) { try { $acc.DoCmd.Close(0, $t.Name, 2) } catch {} } }
    foreach ($q in $acc.CurrentData.AllQueries) { if ($q.IsLoaded) { try { $acc.DoCmd.Close(1, $q.Name, 2) } catch {} } }
}

function Open-Form([string]$name, [string]$where = '', [int]$dataMode = 1, $openArgs = $null) {
    # dataMode: 0 add, 1 edit
    if ($null -eq $openArgs) { $script:a.DoCmd.OpenForm($name, 0, '', $where, $dataMode) }
    else { $script:a.DoCmd.OpenForm($name, 0, '', $where, $dataMode, 0, [string]$openArgs) }
    # the comma stops PowerShell from unrolling the form into its controls
    return ,($script:a.Forms.Item($name))
}

function Open-Report([string]$name, [string]$where) {
    $script:a.DoCmd.OpenReport($name, 2, '', $where)
    try { $script:a.Reports.Item($name).ZoomControl = 0 } catch {}   # fit page to window
}

# Access remembers whether its Field List pane was open and shows it again beside
# datasheets; close it if it is showing (the command toggles, so check first)
function Hide-FieldList {
    Start-Sleep -Milliseconds 500
    $main = [IntPtr]$script:a.hWndAccessApp()
    $open = @([CairnWin]::Children($main) | Where-Object { [CairnWin]::Text($_) -eq 'Field List' -and [CairnWin]::IsWindowVisible($_) }).Count -gt 0
    if ($open) { try { $script:a.DoCmd.RunCommand(42) } catch {} }    # acCmdFieldList
}

# Launch Access the way a user would (double-clicking the file)
function Start-AccessUI([string]$path) {
    $p = Start-Process -FilePath $MsAccess -ArgumentList "`"$path`"" -PassThru
    $StartedPids.Add($p.Id)
    $p
}

# Open with code enabled (like a trusted location) and the start-up menu showing,
# so the shot shows only the problem being staged, not the security warning bar
function Open-Trusted([string]$path) {
    Start-AccessSession $path
    try { if (-not $script:a.CurrentProject.AllForms.Item('frmMainMenu').IsLoaded) { Open-Form 'frmMainMenu' | Out-Null } } catch {}
}

# The VBA editor, maximized and scrolled to one procedure
function Snap-Module([string]$Name, [string]$Title, [string]$Description, [string]$module, [string]$proc) {
    try {
        $script:a.DoCmd.OpenModule($module, $proc)
        $vbe = [IntPtr]$script:a.VBE.MainWindow.HWnd
        [void][CairnWin]::ShowWindow($vbe, 3)
        Write-Step $Name; Start-Sleep -Milliseconds 1200
        $path = Next-ShotPath $Name
        $list = New-Object 'System.Collections.Generic.List[IntPtr]'; $list.Add($vbe); $bmp = [CairnWin]::Capture($list); $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
        Add-Result $Name $Title $Description $path $true
        $script:a.VBE.MainWindow.Visible = $false
    } catch { Add-Result $Name $Title '' '' $false $null $_.Exception.Message }
}

# Pick a tab on the open Property Sheet (Format, Data, Event, Other, All) by sending its
# Win32 tab control TCM_SETCURFOCUS, which switches tabs the way a click does (no keystroke).
# Returns the tab now showing, or 'default' if the tab control can't be found.
function Select-PropertyTab([string]$tabName) {
    if (-not ([System.Management.Automation.PSTypeName]'CairnTab').Type) {
        Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class CairnTab {
            [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l); }'
    }
    Start-Sleep -Milliseconds 800
    $i = [array]::IndexOf(@('Format', 'Data', 'Event', 'Other', 'All'), $tabName)
    $tc = [CairnWin]::Children([IntPtr]$script:a.hWndAccessApp()) | Where-Object { [CairnWin]::Class($_) -eq 'SysTabControl32' -and [CairnWin]::IsWindowVisible($_) } | Select-Object -First 1
    if (-not $tc -or $i -lt 0) { return 'default' }
    [void][CairnTab]::SendMessage($tc, 0x1330, [IntPtr]$i, [IntPtr]::Zero)          # TCM_SETCURFOCUS
    if ([int][CairnTab]::SendMessage($tc, 0x130B, [IntPtr]::Zero, [IntPtr]::Zero) -ne $i) { return 'default' }   # TCM_GETCURSEL
    $tabName
}

# The SQL View editor can take several seconds to draw its text the first time in a
# session. Capture until there is dark text in the top-left of the document area.
function Wait-SqlText([int]$TimeoutMs = 15000) {
    $tmp = Join-Path $WorkDir 'sql-check.png'
    $sw2 = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 1000
        if (-not (Save-ProcessWindows -ProcessId $script:AccPid -Path $tmp)) { continue }
        $bmp = [System.Drawing.Bitmap]::FromFile($tmp)
        $dark = 0
        for ($y = 215; $y -lt [Math]::Min(560, $bmp.Height); $y += 3) {
            for ($x = 260; $x -lt [Math]::Min(700, $bmp.Width); $x += 3) { if ($bmp.GetPixel($x, $y).GetBrightness() -lt 0.5) { $dark++ } }
        }
        $bmp.Dispose()
        if ($dark -gt 40) { break }
    } while ($sw2.ElapsedMilliseconds -lt $TimeoutMs)
    Remove-Item $tmp -ErrorAction SilentlyContinue
}

#------------------------------------------------------------------------------
#  Keystrokes (the 'keystrokes' scenario only, and only with -AllowKeystrokes)
#------------------------------------------------------------------------------
# Real keys go to whichever window is in front, so every key first brings Access
# to the front and checks it stayed there. If anything else is in front, the
# scenario stops rather than type into it.
function Assert-AccessInFront {
    $h = [IntPtr]$script:a.hWndAccessApp()
    [void][CairnWin]::ForceForeground($h)
    Start-Sleep -Milliseconds 250
    $fg = [CairnWin]::GetForegroundWindow()
    if ([CairnWin]::ProcessOf($fg) -ne $script:AccPid) {
        throw "Access isn't the window in front, so the keystrokes stopped rather than type into another program."
    }
}

# Which control has the focus, what it shows, and what's selected in it
function Read-Focus {
    try {
        $c = $script:a.Screen.ActiveControl
        $text = try { [string]$c.Text } catch { '' }
        $sel = try { " (selected: characters $($c.SelStart + 1) to $($c.SelStart + $c.SelLength) of $($text.Length))" } catch { '' }
        "Focus: $($c.Name) shows '$text'$sel."
    } catch { "Focus: couldn't read it ($($_.Exception.Message))." }
}

# Send keys (SendKeys syntax: {TAB}, {ENTER}, +{ENTER} for Shift+Enter, {%} for a
# percent sign), then capture what Access shows and what has the focus.
function Send-Key([string]$keys, [string]$name, [string]$title, [string]$what) {
    Assert-AccessInFront
    [System.Windows.Forms.SendKeys]::SendWait($keys)
    Start-Sleep -Milliseconds 500
    Snap $name $title "$what Keys sent: $keys. $(Read-Focus)" -WaitMs 300
}

# Send keys that open a dialog; the watcher captures it and presses $Actions.
function Send-KeyDialog([string]$keys, [string]$name, [string]$title, [string]$what, [string]$Actions) {
    Assert-AccessInFront
    Snap-Dialog $name $title "$what Keys sent: $keys." -Trigger { [System.Windows.Forms.SendKeys]::SendWait($keys) } -Actions $Actions -TimeoutSec 15 | Out-Null
}

#------------------------------------------------------------------------------
#  Scenarios
#------------------------------------------------------------------------------
$T = @{}   # target record IDs, looked up once the session starts

$Scenarios = @(
    #---------------- Everyday screens ----------------
    @{ Key = 'main-menu'; Group = 'Everyday screens'; Run = {
        Open-Form 'frmMainMenu' | Out-Null
        Snap 'main-menu' 'Main menu' 'The dashboard after signing in: record buttons, month-end reports, open phone messages and follow-ups due.' } }

    @{ Key = 'customer-tabs'; Group = 'Everyday screens'; Run = {
        $f = Open-Form 'frmCustomers' "CustomerID=$($T.KeyCustomer)"
        $tabs = 'Contacts', 'Activities', 'Quotes', 'Orders'
        for ($i = 0; $i -lt 4; $i++) {
            $f.Controls.Item('tabDetails').Value = $i
            Snap ("customer-" + $tabs[$i].ToLower()) "Customer - $($tabs[$i]) tab" "A key account (largest 2025 customer) with the $($tabs[$i]) tab selected."
        } } }

    @{ Key = 'goto-dropdown'; Group = 'Everyday screens'; Run = {
        $f = Open-Form 'frmCustomers' "CustomerID=$($T.KeyCustomer)"
        $c = $f.Controls.Item('cboFind'); $c.SetFocus(); $c.Dropdown()
        Snap 'goto-dropdown' 'Go-to list open' 'The Go to: box dropped down, listing customers alphabetically.' -WaitMs 900 } }

    @{ Key = 'quote-accepted'; Group = 'Everyday screens'; Run = {
        Open-Form 'frmQuotes' "QuoteID=$($T.BigQuote)" | Out-Null
        Snap 'quote-accepted' 'Large accepted quote' 'The largest accepted quote of 2025, with line items and live totals.' } }

    @{ Key = 'order-partly-paid'; Group = 'Everyday screens'; Run = {
        Open-Form 'frmOrders' "OrderID=$($T.PartialOrder)" | Out-Null
        Snap 'order-partly-paid' 'Order with a deposit paid' 'A recent order with a deposit recorded and a balance still due.' } }

    @{ Key = 'order-closed'; Group = 'Everyday screens'; Run = {
        Open-Form 'frmOrders' "OrderID=$($T.ClosedOrder)" | Out-Null
        Snap 'order-closed' 'Closed order, fully paid' 'A 2025 order paid in two installments (deposit + final), balance zero.' } }

    @{ Key = 'simple-forms'; Group = 'Everyday screens'; Run = {
        Open-Form 'frmProducts' "ProductID=$($T.Product)" | Out-Null
        Snap 'products' 'Products' 'Product maintenance form.'
        Close-All
        Open-Form 'frmSalesReps' | Out-Null
        Snap 'sales-reps' 'Sales reps' 'Sales rep maintenance form (commission rate drives the commission statements).'
        Close-All
        Open-Form 'frmCompanyInfo' | Out-Null
        Snap 'company-info' 'Company info' 'Letterhead details printed on quotes and receipts.'
        Close-All
        Open-Form 'frmActivities' "ActivityID=$($T.FollowUp)" | Out-Null
        Snap 'activity-follow-up' 'Activity with a follow-up due' 'A logged activity whose follow-up date is coming up.'
        Close-All
        Open-Form 'frmPhoneMessages' "MessageID=$($T.NewMessage)" | Out-Null
        Snap 'phone-message' 'Phone message (new)' 'A "While You Were Out" message that has not been returned yet.' } }

    #---------------- Chapter 15: one customer entered twice (D03) ----------------
    # The pair is found the way cairn-etl finds it (same phone, email, billing
    # address and ZIP), starting from Granite Bottling, whose two records hold
    # one discount typed two ways. chapter15/outputs/defects.txt lists all 14.
    @{ Key = 'customer-duplicates'; Group = 'Extraction'; Run = {
        $keep = Q1 "SELECT CustomerID FROM Customers WHERE CompanyName = 'Granite Bottling'"
        $twin = Q1 ("SELECT TOP 1 d.CustomerID FROM Customers AS c, Customers AS d WHERE c.CustomerID = $keep " +
                    "AND d.CustomerID <> c.CustomerID AND d.Phone = c.Phone AND d.Email = c.Email " +
                    "AND d.BillAddress = c.BillAddress AND d.BillZip = c.BillZip")
        $db = $script:a.CurrentDb()
        try { $db.QueryDefs.Delete('qryDuplicatePair') } catch {}
        [void]$db.CreateQueryDef('qryDuplicatePair', ("SELECT CustomerID, CompanyName, Phone, Email, BillAddress, BillCity, " +
            "BillZip, CustomerSince, Notes, (SELECT Count(*) FROM Orders AS o WHERE o.CustomerID = c.CustomerID) AS Orders " +
            "FROM Customers AS c WHERE CustomerID IN ($keep, $twin) ORDER BY CustomerID"))
        $script:a.DoCmd.OpenQuery('qryDuplicatePair', 0, 2)    # datasheet, read-only
        Hide-FieldList
        # Fit every column to its contents, so both spellings of the name show in full
        # (the default widths cut them to "Granite Bottlin" / "Grnaite Bottlin"; 2026-11-30)
        try { foreach ($c in $script:a.Screen.ActiveDatasheet.Controls) { try { $c.ColumnWidth = -2 } catch {} } } catch {}
        Snap 'customer-duplicates' 'One customer, two records' ("Customers $keep and $twin side by side: one phone, one email, one address, " +
            "two spellings of the name, and the same discount typed into Notes two ways.")
        Close-All
        Open-Form 'frmCustomers' "CustomerID=$keep" | Out-Null
        Snap 'customer-duplicate-first' 'The first record' "Customer $keep on the Customers form."
        Close-All
        Open-Form 'frmCustomers' "CustomerID=$twin" | Out-Null
        Snap 'customer-duplicate-second' 'The second record' "Customer $twin, the same company entered again, with its own orders." } }

    #---------------- Filling things in ----------------
    @{ Key = 'new-quote'; Group = 'Filling things in'; Run = {
        $f = Open-Form 'frmQuotes' '' 0 $T.KeyCustomer
        Snap 'new-quote-started' 'New quote - customer picked' 'New quote from the customer screen: number, rep, contact and tax rate filled in automatically; not saved yet (pencil icon).'
        $f.Dirty = $false
        $qid = $f.Controls.Item('QuoteID').Value
        foreach ($l in @(@('CS-AQ500', 120, 0.05), @('CS-GW800', 3, 0), @('CS-MK01', 120, 0), @('CS-CLD-12', 120, 0.025), @('CS-SVC-INST', 2, 0))) {
            $pid2 = Q1 "SELECT ProductID FROM Products WHERE SKU='$($l[0])'"
            $price = Q1 "SELECT UnitPrice FROM Products WHERE SKU='$($l[0])'"
            $script:a.CurrentDb().Execute("INSERT INTO QuoteLines (QuoteID, ProductID, Quantity, UnitPrice, DiscountPct) VALUES ($qid, $pid2, $($l[1]), $price, $($l[2]))", 128)
        }
        $sub = $f.Controls.Item('subQuoteLines')
        $sub.Form.Requery(); $f.Recalc()
        Snap 'new-quote-lines' 'New quote - line items added' 'The same quote after adding five line items; totals update live.'
        try {
            $sub.SetFocus(); $sub.Form.Controls.Item('ProductID').SetFocus()
            $script:a.DoCmd.GoToRecord(-1, '', 5)            # new line
            $sub.Form.Controls.Item('ProductID').Dropdown()
            Snap 'quote-product-dropdown' 'Picking a product' 'Product list dropped down on a new quote line.' -WaitMs 900
        } catch { Write-Step 'quote-product-dropdown'; Add-Result 'quote-product-dropdown' 'Picking a product' '' '' $false $null $_.Exception.Message } } }

    @{ Key = 'typing'; Group = 'Filling things in'; Run = {
        $f = Open-Form 'frmPhoneMessages' '' 0
        $f.Controls.Item('ForRepID').Value = $T.SomeRep
        $f.Controls.Item('CallerName').Value = 'Dana Whitfield'
        $f.Controls.Item('CallerCompany').Value = 'Harbor Cold Storage'
        $f.Controls.Item('CallerPhone').Value = '555-0142'
        $f.Controls.Item('Message').Value = 'Freezer 3 alarm keeps firing overnight - wants someone to look at the sensor placement.'
        $f.Controls.Item('Urgent').Value = $true
        Snap 'phone-message-typing' 'Taking a phone message' 'A message half-way through being typed (unsaved).'
        $f.Undo(); Close-All
        $f = Open-Form 'frmActivities' '' 0
        $f.Controls.Item('CustomerID').Value = $T.KeyCustomer
        $ff = $f; [void]$script:a.Run('ActivityCustomerChanged', [ref]$ff)
        $f.Controls.Item('ActivityType').Value = 'Meeting'
        $f.Controls.Item('Subject').Value = 'Expansion planning'
        $f.Controls.Item('Details').Value = 'Walked the new east wing. Needs ~200 air quality sensors and 4 gateways. Budget approved for Q1.'
        $f.Controls.Item('FollowUpDate').Value = (Get-Date).Date.AddDays(7)
        Snap 'activity-typing' 'Logging an activity' 'Logging a meeting; rep and contact defaulted from the customer.'
        $f.Undo() } }

    #---------------- Keystrokes (Chapter 10) ----------------
    # Types into Access with real keys, to record what each key does. Runs only with
    # -AllowKeystrokes. Each shot's caption says the keys sent and what then had the
    # focus; keystrokes-facts.txt holds Access's own settings.
    @{ Key = 'keystrokes'; Group = 'Keystrokes'; Keys = $true; Run = {
        $acc = $script:a
        $opt = { param($name) try { $acc.GetOption($name) } catch { "unreadable: $($_.Exception.Message)" } }
        $yes = try { Q1 'SELECT TOP 1 CInt(IsPrimary) FROM Contacts WHERE IsPrimary' } catch { "unreadable: $($_.Exception.Message)" }
        $facts = @(
            "Access version $($acc.Version), build $($acc.Build)",
            "Behavior entering field: $(& $opt 'Behavior Entering Field')  (0 = select entire field, 1 = go to start of field, 2 = go to end of field)",
            "Move after enter: $(& $opt 'Move After Enter')  (0 = don't move, 1 = next field, 2 = next record)",
            "Arrow key behavior: $(& $opt 'Arrow Key Behavior')  (0 = next field, 1 = next character)",
            "Cursor stops at first/last field: $(& $opt 'Cursor Stops at First/Last Field')",
            "Yes stored as: $yes"
        )
        $facts | Set-Content (Join-Path $OutDir 'keystrokes-facts.txt') -Encoding UTF8
        $facts | ForEach-Object { Write-Host "  $_" -ForegroundColor DarkGray }

        # A new quote for the key customer, saved so lines can be added, with the
        # cursor on the blank line's Product
        $f = Open-Form 'frmQuotes' '' 0 $T.KeyCustomer
        $f.Dirty = $false
        $qid = $f.Controls.Item('QuoteID').Value
        $sub = $f.Controls.Item('subQuoteLines')
        $sub.SetFocus(); $sub.Form.Controls.Item('ProductID').SetFocus()
        $acc.DoCmd.GoToRecord(-1, '', 5)
        Snap 'keys-00-start' 'Keys: the blank line' "A new quote; the cursor on the blank line's Product. $(Read-Focus)"

        # The opening's line, key by key
        Send-Key 'CS-AQ' 'keys-01-sku' 'Keys: typing a SKU' 'Typing the start of a SKU into the Product combo.'
        Send-Key '{TAB}' 'keys-02-tab' 'Keys: Tab to Description' 'Tab from Product.'
        Send-Key '{TAB}' 'keys-03-tab' 'Keys: Tab to Qty' 'Tab from Description: is Qty selected?'
        Send-Key '12' 'keys-04-qty' 'Keys: 12 into Qty' 'Typing 12 over Qty.'
        Send-Key '{TAB}' 'keys-05-tab' 'Keys: Tab to Unit Price' 'Tab from Qty: price filled from the product?'
        Send-Key '{TAB}' 'keys-06-tab' 'Keys: Tab to Discount' 'Tab from Unit Price.'
        Send-Key '5' 'keys-07-discount' 'Keys: 5 into Discount' 'Typing 5 into Discount.'
        Send-Key '{ENTER}' 'keys-08-enter' 'Keys: Enter' 'Enter on the last field of the line: where does the cursor go?'
        $line = Q1 "SELECT TOP 1 'Qty ' & Quantity & ', price ' & UnitPrice & ', discount stored as ' & DiscountPct FROM QuoteLines WHERE QuoteID=$qid ORDER BY QuoteLineID DESC"
        Add-Content (Join-Path $OutDir 'keystrokes-facts.txt') "The line as saved: $line"

        # Up and down in the lines
        Send-Key '{UP}' 'keys-09-up' 'Keys: Up arrow' 'Up arrow from the new blank line.'
        Send-Key '{DOWN}' 'keys-10-down' 'Keys: Down arrow' 'Down arrow back.'

        # Esc: the field, then the record
        # Starts on Qty, not Discount: leaving Discount (the line's last field) saves the
        # line and puts the cursor back on Discount, so a Tab from there can't test Esc
        Send-Key '{UP}' 'keys-11-up' 'Keys: back to the saved line' 'Up to the saved line.'
        $sub.Form.Controls.Item('Quantity').SetFocus()
        Send-Key '99' 'keys-12-type' 'Keys: typing over a field' 'Typing 99 into Qty.'
        Send-Key '{TAB}' 'keys-13-tab' 'Keys: Tab on' 'Tab to the next field: the line now has unsaved changes.'
        Send-Key '7' 'keys-14-type' 'Keys: typing a second field' 'Typing 7 into the next field.'
        Send-Key '{ESC}' 'keys-15-esc' 'Keys: Esc once' 'Esc once: what is undone?'
        Send-Key '{ESC}' 'keys-16-esc' 'Keys: Esc twice' 'Esc again: what is undone now?'

        # Discount: 5 and 5%
        $sub.Form.Controls.Item('DiscountPct').SetFocus()
        Send-Key '5{TAB}' 'keys-17-pct' 'Keys: Discount 5' 'Discount typed as 5, then Tab.'
        $d1 = Q1 "SELECT TOP 1 DiscountPct FROM QuoteLines WHERE QuoteID=$qid ORDER BY QuoteLineID DESC"
        $sub.Form.Controls.Item('DiscountPct').SetFocus()
        # The field adds its own % while typing, so typing 5% gives 5%% and Access refuses it
        # (first run, 2026-11-01): capture that dialog, press OK, then Esc the typing away
        Send-KeyDialog '5{%}{TAB}' 'keys-18-pct' 'Keys: Discount 5%' 'Discount typed as 5%, then Tab.' 'click:OK'
        Send-Key '{ESC}' 'keys-18b-esc' 'Keys: Esc after the refusal' 'Esc to undo the refused 5%.'
        $d2 = Q1 "SELECT TOP 1 DiscountPct FROM QuoteLines WHERE QuoteID=$qid ORDER BY QuoteLineID DESC"
        Add-Content (Join-Path $OutDir 'keystrokes-facts.txt') "Discount typed 5 (after the record saved): $d1; stored after typing 5% (refused, see keys-18) and Esc: $d2"

        # Ctrl+Minus on a line: the delete confirmation, answered No
        $sub.Form.Controls.Item('Quantity').SetFocus()
        Send-KeyDialog '^-' 'keys-19-delete' 'Keys: Ctrl+Minus' 'Ctrl+Minus on a line.' 'click:No'

        # The quote form: a customer not in the list
        $f.Controls.Item('CustomerID').SetFocus()
        Send-Key 'Nobody Ltd' 'keys-20-notinlist' 'Keys: a name not in the list' 'Typing a customer that is not in the list.'
        Send-KeyDialog '{TAB}' 'keys-21-notinlist' 'Keys: Tab out of it' 'Tab out of the Customer combo.' 'click:OK'
        Send-Key '{ESC}' 'keys-22-esc' 'Keys: Esc' 'Esc to undo the typing.'
        # One Esc left 'Nobody Ltd' in place on 2026-11-01, which kept the focus in the combo
        if ([string]$f.Controls.Item('CustomerID').Text -eq 'Nobody Ltd') {
            Send-Key '{ESC}' 'keys-22b-esc' 'Keys: Esc again' 'The first Esc left the typing in place; Esc again.'
        }

        # Two-digit years
        $f.Controls.Item('ValidUntil').SetFocus()
        Send-Key '10/31/29{TAB}' 'keys-23-year29' 'Keys: a two-digit year, 29' 'Typing 10/31/29 into Valid Until.'
        $y29 = $f.Controls.Item('ValidUntil').Value
        $f.Controls.Item('ValidUntil').SetFocus()
        Send-Key '10/31/30{TAB}' 'keys-24-year30' 'Keys: a two-digit year, 30' 'Typing 10/31/30 into Valid Until.'
        $y30 = $f.Controls.Item('ValidUntil').Value
        Add-Content (Join-Path $OutDir 'keystrokes-facts.txt') "10/31/29 became $y29; 10/31/30 became $y30"

        # Shift+Enter saves the record
        Send-Key '+{ENTER}' 'keys-25-save' 'Keys: Shift+Enter' 'Shift+Enter on a changed record.'
        Add-Content (Join-Path $OutDir 'keystrokes-facts.txt') "After Shift+Enter, the quote has unsaved changes: $($f.Dirty)"

        # Page Down: the next record
        $f.Controls.Item('QuoteDate').SetFocus()
        $before = $f.Controls.Item('QuoteNumber').Value
        Send-Key '{PGDN}' 'keys-26-pgdn' 'Keys: Page Down' "Page Down on the quote form (was $before)."
        Add-Content (Join-Path $OutDir 'keystrokes-facts.txt') "Page Down went from $before to $($f.Controls.Item('QuoteNumber').Value)"
        Close-All

        # A datasheet column's menu, for Access's own sort wording
        $acc.DoCmd.OpenTable('Orders', 0, 1)
        Hide-FieldList
        Send-Key '+{F10}' 'keys-27-column-menu' 'Keys: a column''s menu' 'Shift+F10 in the Orders table: the column menu with its sort wording.'
        Send-Key '{ESC}' 'keys-28-esc' 'Keys: closing the menu' 'Esc closes the menu.'
    } }

    #---------------- Dialogs and prompts ----------------
    @{ Key = 'month-end'; Group = 'Dialogs and prompts'; Run = {
        Snap-Dialog 'month-end-prompt' 'Month-end prompt' 'Month-end queries ask for any date in the month.' `
            -Trigger { $script:a.DoCmd.OpenQuery('qryMonthEnd_SalesByRep') } -Actions "text:$ReportMonth;click:OK" | Out-Null
        Snap 'month-end-result' 'Month-end: sales by rep' "Result for $MonthName." } }

    @{ Key = 'commission'; Group = 'Dialogs and prompts'; Run = {
        $m = Open-Form 'frmMainMenu'
        Snap-Dialog 'commission-prompt' 'Commission month prompt' 'Commission Statements button asks which month to run.' `
            -Trigger { [void]$script:a.Run('PrintCommission', [ref]$m) } -Actions "text:$ReportMonth;click:OK" | Out-Null
        try { $script:a.Reports.Item('rptCommission').ZoomControl = 0 } catch {}
        $unpaid = Q1 "SELECT Sum(BalanceDue) FROM qryOrderBalances WHERE OrderStatus<>'Cancelled' AND Format(OrderDate,'yyyymm')='$(([datetime]::Parse($ReportMonth, [Globalization.CultureInfo]'en-US')).ToString('yyyyMM'))'"
        Snap 'commission-report' 'Commission statements' ("Commission statements for $MonthName, one page per rep. Unpaid on that month's orders today: {0:C0}." -f [double]$unpaid) } }

    @{ Key = 'quote-to-order'; Group = 'Dialogs and prompts'; Run = {
        $f = Open-Form 'frmQuotes' "QuoteID=$($T.SentQuote)"
        Snap-Dialog 'quote-to-order-confirm' 'Create order from quote' 'Confirmation before a quote is copied into a sales order.' `
            -Trigger { $ff = $f; [void]$script:a.Run('QuoteToOrder', [ref]$ff) } -Actions 'click:Yes' | Out-Null
        Snap 'order-from-quote' 'Order created from quote' 'The new sales order, with the quote''s lines copied over.' } }

    @{ Key = 'required-field'; Group = 'Dialogs and prompts'; Run = {
        $f = Open-Form 'frmQuotes' '' 0
        $f.Controls.Item('Notes').Value = 'Customer not picked yet'
        Snap-Dialog 'required-field-error' 'Required field missing' 'Saving a quote before picking a customer - Access refuses.' `
            -Trigger { $script:a.DoCmd.RunCommand(97) } -Actions 'click:OK' -TimeoutSec 15 | Out-Null   # acCmdSaveRecord
        try { $f.Undo() } catch {} } }

    @{ Key = 'delete-confirm'; Group = 'Dialogs and prompts'; Run = {
        $f = Open-Form 'frmPhoneMessages' "MessageID=$($T.NewMessage)"
        $f.SetFocus()
        Snap-Dialog 'delete-confirm' 'Delete confirmation' 'Deleting a record asks first (answered No).' `
            -Trigger { $script:a.DoCmd.RunCommand(223) } -Actions 'click:No' -TimeoutSec 15 | Out-Null } }

    @{ Key = 'write-conflict'; Group = 'Dialogs and prompts'; Run = {
        $f = Open-Form 'frmCustomers' "CustomerID=$($T.KeyCustomer)"
        $f.Controls.Item('Phone').Value = '555-1111'
        $eng = New-Object -ComObject DAO.DBEngine.120
        $other = $eng.OpenDatabase($script:SessionPath, $false, $false)
        $other.Execute("UPDATE Customers SET Phone='555-2222' WHERE CustomerID=$($T.KeyCustomer)")
        $other.Close(); [void][Runtime.InteropServices.Marshal]::ReleaseComObject($eng)
        Snap-Dialog 'write-conflict' 'Write conflict (two users)' 'Someone else saved this customer while it was being edited; Access asks what to do (answered Drop Changes).' `
            -Trigger { $f.Dirty = $false } -Actions 'click:Drop Changes' -TimeoutSec 15 | Out-Null } }

    @{ Key = 'duplicate-number'; Group = 'Dialogs and prompts'; Run = {
        # Two users start a quote at the same time. The number is worked out from
        # DMax when the quote is started, so both get the same one; the second save hits the unique index.
        $A = $script:a; $aPid = $script:AccPid
        $fA = Open-Form 'frmQuotes' '' 0 $T.KeyCustomer
        $numA = $fA.Controls.Item('QuoteNumber').Value
        try {
            Start-AccessSession $script:SessionPath          # second user, same file
            $B = $script:a; $bPid = $script:AccPid
            if ($bPid -eq $aPid) { throw 'second Access instance shares the first one''s process' }
            $fB = Open-Form 'frmQuotes' '' 0 $T.KeyCustomer
            $numB = $fB.Controls.Item('QuoteNumber').Value
            $wa = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
            $half = [int]($wa.Width / 2)
            foreach ($pair in @(@($A, 0), @($B, $half))) {
                $h = [IntPtr]$pair[0].hWndAccessApp()
                [void][CairnWin]::ShowWindow($h, 9)              # restore, then put side by side
                [void][CairnWin]::MoveWindow($h, $wa.X + $pair[1], $wa.Y, $half, $wa.Height, $true)
            }
            $same = if ($numA -eq $numB) { "both are given $numA" } else { "they get $numA and $numB" }
            Snap 'same-quote-number' 'Two users, same quote number' "Two people start a new quote at the same moment (left and right); $same. Neither is saved yet." -ProcessId $aPid, $bPid
            $fA.Dirty = $false                                   # first user saves: fine
            Snap-Dialog 'duplicate-number-error' 'Second save fails' "The left-hand user saved $numA first. When the right-hand user saves, the quote number is already taken and Access refuses." `
                -ProcessId $bPid -Trigger { $script:a.DoCmd.RunCommand(97) } -Actions 'click:OK' -TimeoutSec 15 | Out-Null
            try { $fB.Undo() } catch {}
        } finally {
            if ($script:AccPid -ne $aPid) { Stop-AccessSession }
            $script:a = $A; $script:AccPid = $aPid
            [void][CairnWin]::ShowWindow([IntPtr]$A.hWndAccessApp(), 3)
        } } }

    #---------------- Reports ----------------
    @{ Key = 'reports'; Group = 'Reports'; Run = {
        Open-Report 'rptQuote' "QuoteID=$($T.BigQuote)"
        Snap 'report-quote' 'Printable quote' 'Print preview of the large accepted quote.' -WaitMs 2000
        Close-All
        Open-Report 'rptReceipt' "PaymentID=$($T.ReceiptPayment)"
        Snap 'report-receipt' 'Payment receipt' 'Receipt for a deposit: paid to date and balance remaining as of that payment.' -WaitMs 2000 } }

    #---------------- Behind the scenes ----------------
    @{ Key = 'behind-the-scenes'; Group = 'Behind the scenes'; Run = {
        $script:a.DoCmd.OpenTable('Orders')
        Snap 'table-orders' 'Orders table' 'The raw Orders table in datasheet view.'
        Close-All
        try {
            $script:a.DoCmd.RunCommand(133)      # acCmdRelationships
            Snap 'relationships' 'Relationships' 'Table relationships with referential integrity.' -WaitMs 2000
            try { $script:a.DoCmd.Close() } catch {}
        } catch { Write-Step 'relationships'; Add-Result 'relationships' 'Relationships' '' '' $false $null $_.Exception.Message }
        $script:a.DoCmd.OpenForm('frmQuotes', 1)  # design view
        Snap 'design-view' 'Form design view' 'frmQuotes open in Design View.'
        $script:a.DoCmd.Close(2, 'frmQuotes', 2)
        try {
            $script:a.DoCmd.OpenModule('CairnReports', 'PrintCommission')
            $vbe = [IntPtr]$script:a.VBE.MainWindow.HWnd
            [void][CairnWin]::ShowWindow($vbe, 3)
            Write-Step 'vba-editor'; Start-Sleep -Milliseconds 1200
            $path = Next-ShotPath 'vba-editor'
            $list = New-Object 'System.Collections.Generic.List[IntPtr]'; $list.Add($vbe); $bmp = [CairnWin]::Capture($list); $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
            Add-Result 'vba-editor' 'VBA editor' 'The code behind the buttons (CairnReports module).' $path $true
            $script:a.VBE.MainWindow.Visible = $false
        } catch { Add-Result 'vba-editor' 'VBA editor' '' '' $false $null $_.Exception.Message } } }

    #---------------- Sign-in, returns, manufacturer orders, invoices ----------------
    @{ Key = 'login'; Group = 'Sign-in, returns and the manufacturer'; Ops = $true; Run = {
        Close-All
        $script:a.DoCmd.OpenForm('frmLogin')
        $f = $script:a.Forms.Item('frmLogin')
        $f.Controls.Item('txtUser').Value = 'mtorres'
        $f.Controls.Item('txtPassword').Value = 'maya2022'
        Snap 'login-form' 'Sign-in form' 'The start-up sign-in form. The password is masked on screen and stored as plain text in the Users table.'
        $f.Controls.Item('txtPassword').Value = 'wrong'
        Snap-Dialog 'login-wrong-password' 'Wrong password' 'A mistyped password.' `
            -Trigger { $ff = $f; [void]$script:a.Run('LoginCheck', [ref]$ff) } -Actions 'click:OK' -TimeoutSec 15 | Out-Null
        $f.Controls.Item('txtUser').Value = 'nobody'
        $f.Controls.Item('txtPassword').Value = "x' OR '1'='1"
        $ff = $f; [void]$script:a.Run('LoginCheck', [ref]$ff)
        $who = $script:a.TempVars.Item('UserName').Value
        Snap 'login-injection' 'Signed in without a password' ("User name 'nobody', password  x' OR '1'='1  . The sign-in pastes what was typed into its SQL, " +
            "so the WHERE clause becomes true for every active user and Access signs in as the first one: $who.")
        Sign-In 'pshah' } }

    @{ Key = 'users'; Group = 'Sign-in, returns and the manufacturer'; Ops = $true; Run = {
        $script:a.DoCmd.OpenForm('frmUsers', 3)                 # datasheet, as the menu button opens it
        Hide-FieldList
        $left = (Q1 "SELECT Count(*) FROM Users AS u INNER JOIN SalesReps AS r ON u.RepID = r.RepID WHERE u.Active AND NOT r.Active")
        Snap 'users' 'User accounts' "The admin-only Users screen. Passwords are stored as plain text. $left reps who left still have active sign-ins, and the shared 'sales' and 'temp' logins are still on." } }

    @{ Key = 'rma'; Group = 'Sign-in, returns and the manufacturer'; Ops = $true; Run = {
        Open-Form 'frmRMAs' "RMAID=$($T.RepairRMA)" | Out-Null
        Snap 'rma-form' 'Return (RMA)' 'A return routed by the saved query qryRMARouting: under a year in service, so Manufacturer Repair.'
        Close-All
        Open-Form 'frmRMAs' "RMAID=$($T.OrphanRMA)" | Out-Null
        Snap 'rma-no-order' 'RMA for an order that is not in the file' ('The order on this RMA does not exist; the RMAs table has no relationship to Orders. ' +
            'Days in service is blank, every comparison in the routing IIf chain is Null, and the return falls through to Customer Pays Repair.')
        Close-All
        $script:a.DoCmd.OpenQuery('qryRMARouting', 1)           # design view
        try { $script:a.DoCmd.RunCommand(184) } catch {}        # acCmdSQLView
        $n = Q1 "SELECT Count(*) FROM RMAs"
        $bench = Q1 "SELECT Count(*) FROM qryRMARouting WHERE Route = 'Bench Test'"
        Snap 'rma-routing-sql' 'RMA routing rule (SQL)' "qryRMARouting: eight nested IIf calls. The Bench Test branch can never be reached: $bench of $n returns route there." -WaitMs 3500
        Close-All
        $script:a.DoCmd.OpenQuery('qryRMARouting')
        Snap 'rma-routing-result' 'RMA routing results' "The routing query over all $n returns." } }

    @{ Key = 'rma-summary'; Group = 'Sign-in, returns and the manufacturer'; Ops = $true; Run = {
        $m = Open-Form 'frmMainMenu'
        Snap-Dialog 'rma-summary-prompt' 'RMA summary month prompt' 'RMA Summary asks which month to print.' `
            -Trigger { [void]$script:a.Run('PrintRMASummary', [ref]$m) } -Actions "text:$ReportMonth;click:OK" | Out-Null
        try { $script:a.Reports.Item('rptRMASummary').ZoomControl = 0 } catch {}
        Snap 'rma-summary-report' 'RMA summary' "Returns opened in $MonthName, grouped by route." -WaitMs 2000 } }

    @{ Key = 'qualified-leads'; Group = 'Sign-in, returns and the manufacturer'; Ops = $true; Run = {
        $script:a.DoCmd.OpenQuery('qryQualifiedLeads')
        Snap 'qualified-leads' 'Qualified leads' ('qryQualifiedLeads: a Prospect with an open quote of $5,000 or more, or two touches in 90 days in one of three favored industries, ' +
            'and a Director or Manager among its contacts. Existing customers buying more never count.') } }

    @{ Key = 'manufacturer'; Group = 'Sign-in, returns and the manufacturer'; Ops = $true; Run = {
        $ledger = Join-Path $WorkDir 'manufacturer-ledger.json'
        $send = { $ff = $script:mfrForm; [void]$script:a.Run('SendManufacturerOrder', [ref]$ff) }
        function Held([string]$po) { @((Invoke-RestMethod http://localhost:8765/orders) | Where-Object { $_.dealerPo -eq $po } | ForEach-Object { $_.mfrOrderId }) }
        function Logged([long]$oid) { Q1 "SELECT Count(*) FROM ManufacturerOrders WHERE OrderID=$oid" }

        # 1. A normal send; the manufacturer keeps the connection open for the next one
        Start-Mock $ledger
        try {
            $script:mfrForm = Open-Form 'frmOrders' "OrderID=$($T.MfrOrder1)"
            $num = $script:mfrForm.Controls.Item('OrderNumber').Value
            Snap-Dialog 'mfr-sent' 'Order sent to the manufacturer' "Send to Manufacturer on $num. Access freezes until the manufacturer answers (a synchronous MSXML2.XMLHTTP call)." `
                -Trigger $send -Actions 'click:OK' -TextLike '*accepted*' | Out-Null
            Close-All

            # 2. The connection drops on the reused connection: the HTTP stack resends by itself
            $script:mfrForm = Open-Form 'frmOrders' "OrderID=$($T.MfrOrder2)"
            $num = $script:mfrForm.Controls.Item('OrderNumber').Value
            Invoke-RestMethod -Method Post 'http://localhost:8765/control?mode=drop&times=1' | Out-Null
            Snap-Dialog 'mfr-silent-resend' 'Accepted, after a silent resend' ("The manufacturer took $num, then the connection dropped before it answered. " +
                'No error reached Access: the Windows HTTP stack under MSXML2.XMLHTTP sent the POST again on its own, and this is the answer to the second copy.') `
                -Trigger $send -Actions 'click:OK' -TextLike '*accepted*' | Out-Null
            $script:mfrForm.Recalc()
            $held = Held $num
            Snap 'mfr-silent-double' 'Two manufacturer orders, one logged' ("Access logged $(Logged $T.MfrOrder2) call for $num and shows $($script:mfrForm.Controls.Item('txtMfrRef').Value). " +
                "The manufacturer holds $($held.Count): $($held -join ', '). Nobody pressed anything.")
            Close-All
        } finally { Stop-Mock }

        # 3. A fresh connection each time: now the drop reaches Access and the user is asked
        Start-Mock $ledger '-NoKeepAlive -Mode drop -Times 1'
        try {
            $script:mfrForm = Open-Form 'frmOrders' "OrderID=$($T.MfrOrder3)"
            $num = $script:mfrForm.Controls.Item('OrderNumber').Value
            Snap-Dialog 'mfr-retry-prompt' 'The manufacturer did not answer' "The manufacturer took $num, then the connection dropped before it answered. Access offers Retry (pressed)." `
                -Trigger $send -Actions 'click:Retry' -TextLike '*Try again*' `
                -Also @(@{ Name = 'mfr-retry-accepted'; Title = 'The retry is accepted'; TextLike = '*accepted*'; Actions = 'click:OK'
                           Description = 'The retry sends the same request again. Nothing in it says it is a repeat, so the manufacturer creates a second order.' }) | Out-Null
            $script:mfrForm.Recalc()
            $held = Held $num
            Snap 'mfr-double-order' 'One sales order, two manufacturer orders' ("Access logged $(Logged $T.MfrOrder3) calls for $num (one failed, one accepted) and shows $($script:mfrForm.Controls.Item('txtMfrRef').Value). " +
                "The manufacturer holds $($held.Count): $($held -join ', ').")
            Close-All
            $script:a.DoCmd.OpenQuery('qryManufacturerLog')
            Snap 'mfr-log' 'Manufacturer call log' 'qryManufacturerLog, newest first: the calls above as Access recorded them. The silent resend does not appear at all.'
        } finally { Stop-Mock } } }

    # Chapter 11's opening: Send to Manufacturer against a manufacturer that takes
    # 30 s to answer. The call is synchronous, so Access stops reading its messages
    # and Windows marks the window (Not Responding). A hung window can't print
    # itself, so these shots are copied from the screen: opt-in (-AllowScreenCapture),
    # and nothing may cover Access while it runs.
    # Three shots: the frozen window as it sits; then what a rep sees on trying to
    # use it (a click on the window); then a click on its X (Windows asks whether to
    # close the program). A person makes the two clicks when the console says NOW:
    # Windows ignores injected mouse input while the window in front is hung. The
    # "not responding" dialog is never answered Close: Windows takes it down when
    # Access answers, and only if it is still up afterwards does the scenario press Wait.
    @{ Key = 'mfr-frozen'; Group = 'Sign-in, returns and the manufacturer'; Ops = $true; Screen = $true; Run = {
        try {
            Add-Type -Namespace CairnHung -Name W -UsingNamespace System.Text, System.Collections.Generic -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool IsHungAppWindow(IntPtr h);
public delegate bool EnumProc(IntPtr h, IntPtr l);
[DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr l);
[DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
[DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
[DllImport("user32.dll")] public static extern short GetAsyncKeyState(int vk);
[StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
[StructLayout(LayoutKind.Sequential)] public struct CURSORINFO { public int cbSize; public int flags; public IntPtr hCursor; public POINT pt; }
[StructLayout(LayoutKind.Sequential)] public struct ICONINFO { public bool fIcon; public int xHotspot; public int yHotspot; public IntPtr hbmMask; public IntPtr hbmColor; }
[DllImport("user32.dll")] static extern bool GetCursorInfo(ref CURSORINFO ci);
[DllImport("user32.dll")] static extern bool GetIconInfo(IntPtr h, out ICONINFO ii);
[DllImport("user32.dll")] static extern bool DrawIconEx(IntPtr hdc, int x, int y, IntPtr h, int cx, int cy, int step, IntPtr brush, int flags);
[DllImport("user32.dll")] static extern IntPtr LoadCursor(IntPtr inst, int id);
[DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr h);
// Titles of every visible top-level window containing `part`. Reading another
// process's title doesn't send it a message, so a hung window can't block this.
public static List<string> Titles(string part) {
    var found = new List<string>();
    foreach (var h in Find(part, 0)) { var sb = new StringBuilder(512); GetWindowText(h, sb, 512); found.Add(sb.ToString()); }
    return found;
}
// Visible top-level windows whose title contains `part`, from any process but `notPid`
public static List<IntPtr> Find(string part, uint notPid) {
    var found = new List<IntPtr>();
    EnumWindows((h, l) => {
        if (!IsWindowVisible(h)) return true;
        uint p; GetWindowThreadProcessId(h, out p);
        if (notPid != 0 && p == notPid) return true;
        var sb = new StringBuilder(512); GetWindowText(h, sb, 512);
        if (sb.ToString().Contains(part)) found.Add(h);
        return true;
    }, IntPtr.Zero);
    return found;
}
// A screen copy leaves the cursor out; draw it in where it is, and say which it was
public static string DrawCursor(IntPtr hdc) {
    var ci = new CURSORINFO(); ci.cbSize = Marshal.SizeOf(ci);
    if (!GetCursorInfo(ref ci) || ci.flags != 1) return "hidden";
    ICONINFO ii; int hx = 0, hy = 0;
    if (GetIconInfo(ci.hCursor, out ii)) {
        hx = ii.xHotspot; hy = ii.yHotspot;
        if (ii.hbmMask != IntPtr.Zero) DeleteObject(ii.hbmMask);
        if (ii.hbmColor != IntPtr.Zero) DeleteObject(ii.hbmColor);
    }
    DrawIconEx(hdc, ci.pt.X - hx, ci.pt.Y - hy, ci.hCursor, 0, 0, 0, IntPtr.Zero, 3);
    if (ci.hCursor == LoadCursor(IntPtr.Zero, 32514)) return "busy (hourglass)";
    if (ci.hCursor == LoadCursor(IntPtr.Zero, 32650)) return "working in background";
    if (ci.hCursor == LoadCursor(IntPtr.Zero, 32512)) return "arrow";
    return "other";
}
'@
        } catch {}   # already added in this session
        Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
        $delay = 45
        function Copy-Screen([string]$path) {
            $sb = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
            $bmp = New-Object System.Drawing.Bitmap $sb.Width, $sb.Height
            $g = [System.Drawing.Graphics]::FromImage($bmp)
            $g.CopyFromScreen($sb.Left, $sb.Top, 0, 0, $bmp.Size)
            $hdc = $g.GetHdc(); $cursor = [CairnHung.W]::DrawCursor($hdc); $g.ReleaseHdc($hdc)
            $g.Dispose()
            $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
            $bmp.Dispose()
            $cursor
        }
        # Everything a dialog says, read through UI Automation (names of its parts)
        function Read-Uia([IntPtr]$h) {
            $el = [System.Windows.Automation.AutomationElement]::FromHandle($h)
            $names = foreach ($e in $el.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) { $e.Current.Name }
            @($names | Where-Object { $_ } | Select-Object -Unique)
        }
        $ledger = Join-Path $WorkDir 'manufacturer-frozen-ledger.json'
        $answer = Join-Path $WorkDir 'mfr-frozen-answer.png'
        $sender = $null; $w = $null
        Start-Mock $ledger "-Mode slow -DelaySec $delay"
        try {
            $f = Open-Form 'frmOrders' "OrderID=$($T.MfrOrder4)"
            $num = $f.Controls.Item('OrderNumber').Value
            $main = [IntPtr]$script:a.hWndAccessApp()
            Write-Step 'mfr-frozen'
            # When the manufacturer finally answers, Access says so; this watcher clicks OK.
            $w = Start-Watcher $script:AccPid $answer 'click:OK' '*accepted*' ($delay + 40)
            # The call blocks whoever makes it, so another PowerShell makes it, through
            # its own connection to this Access. The harness stays free to take the shot.
            $cmd = "`$a = [Runtime.InteropServices.Marshal]::GetActiveObject('Access.Application'); " +
                   "`$f = `$a.Forms.Item('frmOrders'); [void]`$a.Run('SendManufacturerOrder', [ref]`$f)"
            $enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($cmd))
            $sw = [Diagnostics.Stopwatch]::StartNew()
            $sender = Start-Process powershell -WindowStyle Hidden -PassThru -ArgumentList "-NoProfile -EncodedCommand $enc"
            [void][CairnWin]::ForceForeground($main)
            Start-Sleep -Seconds 8      # Windows calls a window hung after 5 s without reading messages

            # 1. As it sits
            $hung = [CairnHung.W]::IsHungAppWindow($main)
            $titles = @([CairnHung.W]::Titles('Not Responding'))
            $path = Next-ShotPath 'mfr-frozen'
            $ok = $false; $note = $null
            try { [void](Copy-Screen $path); $ok = $true } catch { $note = $_.Exception.Message }
            $seen = if ($titles.Count) { "Title bar read back: '$($titles -join "', '")'." } else { 'No window title contained (Not Responding).' }
            Add-Result 'mfr-frozen' 'Access frozen, waiting for the manufacturer' ("Send to Manufacturer on $num, with the manufacturer taking $delay s to answer. " +
                "Captured $([int]$sw.Elapsed.TotalSeconds) s in: IsHungAppWindow = $hung. $seen The call is a synchronous MSXML2.XMLHTTP request, so nothing on screen responds until it returns.") `
                $path $ok $null $note

            # 2 and 3 need a person at the mouse. While the window in front is hung, Windows
            # ignores injected input: SetCursorPos fails and mouse_event moves nothing
            # (tested on the Windows machine, 2026-11-03). So the person clicks, and the
            # scenario watches for the click and for Windows' question, and shoots each.
            $ghost = @([CairnHung.W]::Find('Not Responding', 0)) | Select-Object -First 1
            Write-Host ''
            Write-Host '    NOW: click once on the empty area right of the order, then click the X at top right.' -ForegroundColor Yellow
            Write-Host '    Do not click either button in the box Windows shows.' -ForegroundColor Yellow
            Write-Step 'mfr-frozen-clicked'
            $path = Next-ShotPath 'mfr-frozen-clicked'
            $clicked = $false
            if ($hung -and $ghost) {
                $until = (Get-Date).AddSeconds(20)
                while (-not $clicked -and (Get-Date) -lt $until) {
                    if ([CairnHung.W]::GetAsyncKeyState(1) -band 0x8000) {
                        while ([CairnHung.W]::GetAsyncKeyState(1) -band 0x8000) { Start-Sleep -Milliseconds 30 }
                        $clicked = $true
                    } else { Start-Sleep -Milliseconds 30 }
                }
            }
            if (-not $clicked) {
                Add-Result 'mfr-frozen-clicked' 'Clicking the frozen window' '' '' $false $null $(if ($hung) { 'no click within 20 s' } else { 'Access was not marked hung' })
            } else {
                Start-Sleep -Milliseconds 2000    # give Windows a moment to react to the click
                $cursor = Copy-Screen $path
                Add-Result 'mfr-frozen-clicked' 'Clicking the frozen window' ("The same freeze after a click on the window, " +
                    "$([int]$sw.Elapsed.TotalSeconds) s in. Cursor at capture: $cursor.") $path $true
            }

            # 3. A click on its X: Windows asks whether to close the program
            Write-Step 'mfr-frozen-close'
            $path = Next-ShotPath 'mfr-frozen-close'
            $dlg = $null
            if ($hung) {
                $until = (Get-Date).AddSeconds(25)
                while (-not $dlg -and (Get-Date) -lt $until) {
                    Start-Sleep -Milliseconds 200
                    # titled "Microsoft Access" (the program's name), not the database's title (seen 2026-11-03)
                    $dlg = @([CairnHung.W]::Find('Microsoft Access', [uint32]$script:AccPid)) | Where-Object { $_ -ne $ghost } | Select-Object -First 1
                }
            }
            if (-not $dlg) {
                Add-Result 'mfr-frozen-close' 'Trying to close it' '' '' $false $null 'no not-responding dialog appeared within 25 s'
            } else {
                Start-Sleep -Milliseconds 1000
                $cursor = Copy-Screen $path
                $said = (Read-Uia $dlg) -join ' | '
                Add-Result 'mfr-frozen-close' 'Trying to close it' ("The X on the frozen window, clicked about $([int]$sw.Elapsed.TotalSeconds) s in. " +
                    "Windows asks: $said. Cursor at capture: $cursor. Not answered: Windows takes the question down when Access responds.") $path $true
            }
            if ($sender -and -not $sender.WaitForExit(($delay + 40) * 1000)) { Stop-Process -Id $sender.Id -Force -ErrorAction SilentlyContinue }
            if ($w) { [void]$w.WaitForExit(($delay + 55) * 1000); [void](Read-WatcherResult $answer) }
            # Still asking after Access answered? Press Wait (never Close)
            foreach ($h in @([CairnHung.W]::Find('Microsoft Access', [uint32]$script:AccPid))) {
                $el = [System.Windows.Automation.AutomationElement]::FromHandle($h)
                $btn = $el.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) |
                    Where-Object { $_.Current.Name -like 'Wait*' } | Select-Object -First 1
                if ($btn) { try { $btn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() } catch {} }
            }
            Close-All
        } finally {
            if ($sender -and -not $sender.HasExited) { Stop-Process -Id $sender.Id -Force -ErrorAction SilentlyContinue }
            Stop-Mock
        } } }

    @{ Key = 'invoice'; Group = 'Sign-in, returns and the manufacturer'; Ops = $true; Run = {
        Open-Report 'rptInvoice' "OrderID=$($T.PartialOrder)"
        Snap 'invoice' 'Invoice' 'Invoice laid out for a window envelope, with a tear-off remittance stub.' -WaitMs 2000
        Close-All
        $n = Q1 "SELECT Count(*) FROM OrderLines WHERE OrderID=$($T.BigInvoice)"
        $clipped = Q1 "SELECT Count(*) FROM (SELECT OrderID FROM OrderLines GROUP BY OrderID HAVING Count(*) > 6)"
        $orders = Q1 "SELECT Count(*) FROM Orders"
        Open-Report 'rptInvoice' "OrderID=$($T.BigInvoice)"
        Snap 'invoice-clipped' 'Invoice with lines missing' ("This order has $n lines; the invoice's fixed line box prints 6. The totals still include all $n, " +
            "so the page doesn't add up. $clipped of $orders orders in the history print this way.") -WaitMs 2000
        Close-All
        Open-Form 'frmOrders' "OrderID=$($T.BigInvoice)" | Out-Null
        Snap 'invoice-clipped-order' 'The same order on screen' "All $n lines, as entered." } }

    #---------------- Where the rules live (chapter 7) ----------------
    @{ Key = 'commission-sql'; Group = 'Where the rules live'; Run = {
        $script:a.DoCmd.OpenQuery('qryCommissionDetail', 1)     # design view
        try { $script:a.DoCmd.RunCommand(184) } catch {}        # acCmdSQLView
        Wait-SqlText
        Snap 'commission-sql' 'Commission rule (SQL)' 'qryCommissionDetail in SQL View: the query the commission statements print from.' -WaitMs 500 } }

    @{ Key = 'row-source'; Group = 'Where the rules live'; Run = {
        $script:a.DoCmd.OpenForm('frmQuotes', 1)                # design view
        $f = $script:a.Forms.Item('frmQuotes')
        $c = $f.Controls.Item('CustomerID')
        $c.InSelection = $true
        $rs = [string]$c.RowSource
        try { $script:a.DoCmd.RunCommand(287) } catch {}        # acCmdProperties
        $tab = Select-PropertyTab 'Data'
        # widen the docked sheet so the whole SELECT shows; Access remembers the width, so put it back after
        $sheet = $null; $oldWidth = $null
        try { $sheet = $script:a.CommandBars.Item('Property Sheet'); $oldWidth = $sheet.Width; $sheet.Width = 720 } catch {}
        try {
            Snap 'row-source' 'Customer combo box: Row Source' ("frmQuotes in Design View, Customer combo box (CustomerID) selected, Property Sheet on the $tab tab. Row Source: $rs") -WaitMs 1500
        } finally { if ($sheet -and $oldWidth) { try { $sheet.Width = $oldWidth } catch {} } } } }

    @{ Key = 'vba-doccustomerchanged'; Group = 'Where the rules live'; Run = {
        Snap-Module 'vba-doccustomerchanged' 'VBA: DocCustomerChanged' 'CairnForms module at DocCustomerChanged, run when the customer is picked on a quote or order.' 'CairnForms' 'DocCustomerChanged' } }

    @{ Key = 'vba-quotetoorder'; Group = 'Where the rules live'; Run = {
        Snap-Module 'vba-quotetoorder' 'VBA: QuoteToOrder' 'CairnForms module at QuoteToOrder, which copies an accepted quote into a sales order.' 'CairnForms' 'QuoteToOrder' } }

    @{ Key = 'payment-terms'; Group = 'Where the rules live'; Run = {
        $f = Open-Form 'frmCustomers' 'CustomerID=194'
        $name = $f.Controls.Item('CompanyName').Value
        $terms = $f.Controls.Item('PaymentTerms').Value
        $c = $f.Controls.Item('PaymentTerms'); $c.SetFocus(); $c.Dropdown()
        Snap 'payment-terms' 'Payment terms list' "Customer 194, $name, with the Terms list dropped down. Saved terms: $terms. List: $(([string]$c.RowSource) -replace '"', '')." -WaitMs 900 } }

    #---------------- Locks and failures (separate copies, launched like a user would) ----------------
    @{ Key = 'security-warning'; Group = 'Locks and failures'; Failure = $true; Run = {
        $p = Start-AccessUI (New-WorkCopy 'untrusted')
        Start-Sleep -Seconds 7
        Snap 'security-warning' 'Opened from an untrusted folder' 'Normal double-click open: Access disables the code and shows the SECURITY WARNING bar. The sign-in form still appears, but its button, and every other button, does nothing until Enable Content is clicked.' -ProcessId $p.Id -WaitMs 500
        Stop-OurProcess $p.Id } }

    @{ Key = 'exclusive-lock'; Group = 'Locks and failures'; Failure = $true; Run = {
        $path = New-WorkCopy 'exclusive'
        $eng = New-Object -ComObject DAO.DBEngine.120
        $held = $eng.OpenDatabase($path, $true)          # someone else has it open exclusively
        try {
            $p = Start-AccessUI $path
            $i = Snap-Dialog 'exclusive-lock' 'File opened exclusively by someone else' 'Another program holds the database open exclusively; a second user cannot get in.' -ProcessId $p.Id -TimeoutSec 25
            Stop-OurProcess $p.Id
        } finally { $held.Close(); [void][Runtime.InteropServices.Marshal]::ReleaseComObject($eng) } } }

    @{ Key = 'lock-file-held'; Group = 'Locks and failures'; Failure = $true; Run = {
        $path = New-WorkCopy 'lockheld'
        $lock = [IO.Path]::ChangeExtension($path, '.laccdb')
        $fs = [IO.File]::Open($lock, 'OpenOrCreate', 'ReadWrite', 'None')   # a stuck .laccdb nobody can touch
        try {
            Open-Trusted $path
            Snap 'lock-file-held-window' 'Lock file stuck - what Access shows' 'The .laccdb lock file is held by another process (e.g. a crashed session on a file share). No error appears: Access opens the file anyway.'
            Stop-AccessSession
        } finally { $fs.Dispose() } } }

    @{ Key = 'read-only'; Group = 'Locks and failures'; Failure = $true; Run = {
        $path = New-WorkCopy 'readonly'
        Set-ItemProperty $path -Name IsReadOnly -Value $true
        Open-Trusted $path
        Snap 'read-only-window' 'Read-only file - what Access shows' 'The .accdb is marked read-only (e.g. copied from a CD or a locked share). No dialog: Access opens it with a READ-ONLY bar, and edits are refused.' -WaitMs 2000
        Stop-AccessSession
        Set-ItemProperty $path -Name IsReadOnly -Value $false } }

    @{ Key = 'corrupt'; Group = 'Locks and failures'; Failure = $true; Run = {
        $path = New-WorkCopy 'corrupt'
        $fs = [IO.File]::Open($path, 'Open', 'ReadWrite')
        $junk = New-Object byte[] 4096; (New-Object Random 7).NextBytes($junk)
        $fs.Write($junk, 0, $junk.Length); $fs.Dispose()          # wreck the file header
        $p = Start-AccessUI $path
        Snap-Dialog 'corrupt-file' 'Corrupt database file' 'The file header is damaged; Access cannot recognize it.' -ProcessId $p.Id -TimeoutSec 25 | Out-Null
        Stop-OurProcess $p.Id } }

    @{ Key = 'crash'; Group = 'Locks and failures'; Failure = $true; Run = {
        $path = New-WorkCopy 'crash'
        Start-AccessSession $path
        $f = Open-Form 'frmCustomers' "CustomerID=$($T.KeyCustomer)"
        $f.Controls.Item('Phone').Value = '555-9999'          # unsaved edit
        Snap 'crash-before' 'Before the crash - unsaved edit' 'Editing a phone number (pencil icon), not saved yet.'
        $crashPid = $script:AccPid
        try { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($script:a) } catch {}
        $script:a = $null
        Stop-Process -Id $crashPid -Force; Start-Sleep -Seconds 2          # simulate a crash / power cut
        $lockLeft = Test-Path ([IO.Path]::ChangeExtension($path, '.laccdb'))
        $eng = New-Object -ComObject DAO.DBEngine.120
        $chk = $eng.OpenDatabase($path, $false, $true)
        $phone = $chk.OpenRecordset("SELECT Phone FROM Customers WHERE CustomerID=$($T.KeyCustomer)").Fields.Item(0).Value
        $chk.Close(); [void][Runtime.InteropServices.Marshal]::ReleaseComObject($eng)
        $desc = "Access was killed mid-edit, then reopened. Stale lock file left behind: $(if ($lockLeft) {'yes'} else {'no'}). Phone after the crash: $phone (the unsaved 555-9999 edit was lost)."
        Open-Trusted $path
        Open-Form 'frmCustomers' "CustomerID=$($T.KeyCustomer)" | Out-Null
        Snap 'crash-reopen-window' 'Reopening after a crash' $desc -WaitMs 2000
        Stop-AccessSession } }
)

#------------------------------------------------------------------------------
#  Run
#------------------------------------------------------------------------------
function Want($s) {
    if ($SkipFailureScenarios -and $s.Failure) { return $false }
    # $s['Keys'], not $s.Keys: on a hashtable without a Keys entry, .Keys is the list of
    # its key names, which is never empty, so every scenario counted as typing (2026-11-03)
    if ($s['Keys'] -and -not $AllowKeystrokes) { return $false }   # types into Access: opt-in only
    if ($s['Screen'] -and -not $AllowScreenCapture) { return $false }   # copies the screen: opt-in only
    if ($s.Ops -and -not $script:HasOps) { return $false }    # database built before AddOperationsTables
    foreach ($o in $Only) { if ($s.Key -like $o -or $s.Group -like $o) { return $true } }
    $false
}

Write-Host "Cairn screenshot harness" -ForegroundColor Cyan
Write-Host "  source : $Database"
Write-Host "  output : $OutDir"
Write-Host "  temp   : $WorkDir"
Write-Host "  Access windows will appear while this runs - leave them alone until it finishes." -ForegroundColor Yellow
if ($AllowKeystrokes) { Write-Host "  -AllowKeystrokes: this run TYPES into Access. Don't touch the keyboard or mouse until it says Done." -ForegroundColor Yellow }
$sw = [Diagnostics.Stopwatch]::StartNew()

try {
    # One shared session for the everyday / dialog / report scenarios
    $script:SessionPath = New-WorkCopy 'session'
    Start-AccessSession $script:SessionPath
    if (-not $KeepPlaceholderLetterhead) {
        $script:a.CurrentDb().Execute("UPDATE CompanyInfo SET Address1='1200 Innovation Way', City='Sacramento', State='CA', Zip='95814', Phone='(916) 555-0100'", 128)
    }
    $T.KeyCustomer = Q1 "SELECT TOP 1 CustomerID FROM qryOrderTotals WHERE Year(OrderDate)=2025 GROUP BY CustomerID ORDER BY Sum(Subtotal) DESC"
    $T.BigQuote = Q1 "SELECT TOP 1 QuoteID FROM qryQuoteTotals WHERE QuoteStatus='Accepted' AND Year(QuoteDate)=2025 ORDER BY QuoteTotal DESC"
    $T.PartialOrder = Q1 "SELECT TOP 1 OrderID FROM qryOrderBalances WHERE AmountPaid>0 AND BalanceDue>0.005 AND OrderStatus<>'Cancelled' ORDER BY OrderDate DESC"
    $T.ClosedOrder = Q1 "SELECT TOP 1 b.OrderID FROM qryOrderBalances AS b WHERE b.OrderStatus='Closed' AND Year(b.OrderDate)=2025 AND (SELECT Count(*) FROM Payments AS p WHERE p.OrderID=b.OrderID)=2 ORDER BY b.OrderTotal DESC"
    $T.ReceiptPayment = Q1 "SELECT TOP 1 PaymentID FROM Payments WHERE OrderID=$($T.PartialOrder) ORDER BY PaymentDate"
    $T.FollowUp = Q1 "SELECT TOP 1 ActivityID FROM qryFollowUpsDue ORDER BY FollowUpDate DESC"
    $T.NewMessage = Q1 "SELECT TOP 1 MessageID FROM qryOpenPhoneMessages ORDER BY ReceivedAt DESC"
    $T.SentQuote = Q1 "SELECT TOP 1 QuoteID FROM Quotes WHERE QuoteStatus='Sent' ORDER BY QuoteDate DESC"
    $T.Product = Q1 "SELECT ProductID FROM Products WHERE SKU='CS-AQ500'"
    $T.SomeRep = Q1 "SELECT TOP 1 RepID FROM SalesReps WHERE Active ORDER BY RepID"
    $T.BigInvoice = Q1 "SELECT TOP 1 OrderID FROM OrderLines GROUP BY OrderID ORDER BY Count(*) DESC, OrderID DESC"
    $script:HasOps = $true
    try {
        $T.RepairRMA = Q1 "SELECT TOP 1 RMAID FROM qryRMARouting WHERE Route = 'Manufacturer Repair' ORDER BY OpenedDate DESC"
        $T.OrphanRMA = Q1 ("SELECT TOP 1 q.RMAID FROM qryRMARouting AS q INNER JOIN RMAs AS r ON q.RMAID = r.RMAID " +
                           "WHERE r.OrderID Is Not Null AND q.OrderNumber Is Null AND q.Route = 'Customer Pays Repair' ORDER BY r.OpenedDate DESC")
        # recent orders with hardware that haven't gone to the manufacturer yet
        $mfrSql = "SELECT TOP 1 o.OrderID FROM Orders AS o WHERE o.OrderStatus <> 'Cancelled' " +
                  "AND NOT EXISTS (SELECT 1 FROM ManufacturerOrders AS m WHERE m.OrderID = o.OrderID) " +
                  "AND EXISTS (SELECT 1 FROM qryOrderLines AS l WHERE l.OrderID = o.OrderID AND l.Category IN ('Sensor','Gateway')) "
        $T.MfrOrder1 = Q1 ($mfrSql + "ORDER BY o.OrderDate DESC, o.OrderID DESC")
        $T.MfrOrder2 = Q1 ($mfrSql + "AND o.OrderID <> $($T.MfrOrder1) ORDER BY o.OrderDate DESC, o.OrderID DESC")
        $T.MfrOrder3 = Q1 ($mfrSql + "AND o.OrderID NOT IN ($($T.MfrOrder1), $($T.MfrOrder2)) ORDER BY o.OrderDate DESC, o.OrderID DESC")
        $T.MfrOrder4 = Q1 ($mfrSql + "AND o.OrderID NOT IN ($($T.MfrOrder1), $($T.MfrOrder2), $($T.MfrOrder3)) ORDER BY o.OrderDate DESC, o.OrderID DESC")
    } catch { $script:HasOps = $false }

    foreach ($s in ($Scenarios | Where-Object { -not $_.Failure })) {
        if (-not (Want $s)) { continue }
        if ($script:Group -ne $s.Group) { $script:Group = $s.Group; Write-Host $s.Group -ForegroundColor Cyan }
        try { & $s.Run } catch { Write-Host "  $($s.Key) failed: $($_.Exception.Message)" -ForegroundColor Red; Add-Result $s.Key $s.Key '' '' $false $null $_.Exception.Message }
        try { Close-All } catch {}
    }
    Stop-AccessSession

    foreach ($s in ($Scenarios | Where-Object { $_.Failure })) {
        if (-not (Want $s)) { continue }
        if ($script:Group -ne $s.Group) { $script:Group = $s.Group; Write-Host $s.Group -ForegroundColor Cyan }
        try { & $s.Run } catch { Write-Host "  $($s.Key) failed: $($_.Exception.Message)" -ForegroundColor Red; Add-Result $s.Key $s.Key '' '' $false $null $_.Exception.Message }
        Stop-AccessSession
    }
}
finally {
    Stop-AccessSession
    foreach ($id in $StartedPids) { Stop-OurProcess $id }
    Stop-Mock
    Dismount-WorkDrive
    if (-not $KeepTemp) { Start-Sleep -Seconds 1; Remove-Item -LiteralPath $WorkDir -Recurse -Force -ErrorAction SilentlyContinue }
}

#------------------------------------------------------------------------------
#  Gallery
#------------------------------------------------------------------------------
$Results | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $OutDir 'manifest.json') -Encoding UTF8

function HtmlEnc([string]$s) { [System.Net.WebUtility]::HtmlEncode($s) }
$sb = New-Object System.Text.StringBuilder
[void]$sb.Append(@"
<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Cairn screenshots $stamp</title>
<style>
:root{--bg:#f6f7f9;--card:#fff;--ink:#1d2430;--muted:#5d6675;--line:#dfe3ea;--accent:#1f4e79;--warn:#9a5b00;color-scheme:light}
@media (prefers-color-scheme:dark){:root{--bg:#14171c;--card:#1d2128;--ink:#e6e9ee;--muted:#a0a8b5;--line:#2e343e;--accent:#8db8e6;--warn:#e0a650;color-scheme:dark}}
body{margin:0;background:var(--bg);color:var(--ink);font:14px/1.5 system-ui,Segoe UI,sans-serif}
main{max-width:1400px;margin:auto;padding:24px 16px}
h1{margin:0 0 4px;font-size:22px}h2{margin:32px 0 12px;font-size:17px;color:var(--accent);border-bottom:1px solid var(--line);padding-bottom:6px}
.meta{color:var(--muted);margin:0 0 8px}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,420px),1fr));gap:16px}
figure{margin:0;background:var(--card);border:1px solid var(--line);border-radius:8px;overflow:hidden}
figure img{display:block;width:100%;aspect-ratio:16/9;object-fit:cover;object-position:top left;border-bottom:1px solid var(--line)}
figcaption{padding:10px 12px}figcaption b{display:block}figcaption p{margin:4px 0 0;color:var(--muted)}
.num{color:var(--muted);font-variant-numeric:tabular-nums;margin-right:6px}
.dlg{margin-top:6px;padding:6px 8px;border-left:3px solid var(--accent);background:var(--bg);font-size:13px}
.miss{padding:24px 12px;color:var(--warn)}
</style></head><body><main>
<h1>Cairn Systems - screenshots</h1>
<p class="meta">$(HtmlEnc $stamp) &middot; source $(HtmlEnc (Split-Path $Database -Leaf)) &middot; $(@($Results | Where-Object Ok).Count) of $($Results.Count) captured &middot; $([int]$sw.Elapsed.TotalSeconds)s</p>
"@)
foreach ($g in ($Results | Group-Object Group)) {
    [void]$sb.Append("<h2>$(HtmlEnc $g.Name)</h2><div class=""grid"">")
    foreach ($r in $g.Group) {
        [void]$sb.Append('<figure>')
        if ($r.Ok) { [void]$sb.Append("<a href=""$($r.File)""><img loading=""lazy"" src=""$($r.File)"" alt=""$(HtmlEnc $r.Title)""></a>") }
        else { [void]$sb.Append("<div class=""miss"">Not captured</div>") }
        $num = if ($r.File) { ($r.File -split '-')[0] } else { '' }
        [void]$sb.Append("<figcaption><b><span class=""num"">$num</span>$(HtmlEnc $r.Title)</b><p>$(HtmlEnc $r.Description)</p>")
        if ($r.DialogTitle) { [void]$sb.Append("<div class=""dlg""><b>$(HtmlEnc $r.DialogTitle)</b>$(HtmlEnc $r.DialogText)<br><span class=""meta"">Buttons: $(HtmlEnc $r.DialogButtons) &middot; harness: $(HtmlEnc $r.Actions)</span></div>") }
        if ($r.Note) { [void]$sb.Append("<p>$(HtmlEnc $r.Note)</p>") }
        [void]$sb.Append('</figcaption></figure>')
    }
    [void]$sb.Append('</div>')
}
[void]$sb.Append('</main></body></html>')
Set-Content (Join-Path $OutDir 'index.html') $sb.ToString() -Encoding UTF8

$okCount = @($Results | Where-Object Ok).Count
Write-Host ""
Write-Host "Done: $okCount of $($Results.Count) screenshots in $([int]$sw.Elapsed.TotalSeconds)s" -ForegroundColor Cyan
Write-Host "Gallery: $(Join-Path $OutDir 'index.html')"
