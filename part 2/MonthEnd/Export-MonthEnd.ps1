<#
.SYNOPSIS
    Runs V1's month-end queries in Access for one month and writes each
    one's rows to a CSV, as Access returns them. Chapter 15 compares V2's
    month-end lists against these (chapter15/WINDOWS.md, W1).

.DESCRIPTION
    Works on a copy in %TEMP%\CairnMonthEnd: the History file you point
    it at is hashed, copied, and never opened. Access runs the queries
    itself (they use Nz and CCur, which only Access has), hidden.

    Writes to <Out>\<yyyy-MM>\:
      qryMonthEnd_Orders.csv          qryMonthEnd_SalesByRep.csv
      qryMonthEnd_SalesByProduct.csv  qryMonthEnd_CashReceived.csv
      qryMonthEnd_QuotePipeline.csv   qryCommissionDetail.csv
      run.txt   Access version, the file's SHA-256, each query's rows,
                columns and time, and each rep's commission total.

    Values are written as Access hands them over, never rounded or
    formatted for display: Currency and Decimal in full, Double in
    round-trip form, dates as yyyy-MM-dd HH:mm:ss, Null as an empty
    field (empty text is ""), Yes/No as True/False. Text is quoted only
    when it holds a comma, a quote or a line break. UTF-8, no BOM.

    The five month-end queries take V1's own prompt, [Month (any date in
    month)], set to the first of the month. qryCommissionDetail has no
    prompt: V1's commission report filters it by OrderDate when it opens
    (CommissionCriteria in CairnReports.bas), and so does this script,
    sorted by rep, date and order number.

.EXAMPLE
    .\Export-MonthEnd.ps1 -Month 2026-09 -Out ..\..\chapter15\outputs\v1-month-end
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^\d{4}-\d{2}$')][string]$Month,
    [string]$Out,         # default ..\..\chapter15\outputs\v1-month-end
    [string]$Database,    # default ..\CairnSystems_History.accdb
    [switch]$KeepTemp
)
$ErrorActionPreference = 'Stop'
$inv = [Globalization.CultureInfo]::InvariantCulture

# Defaults are set here, not in param(): under `powershell -File`,
# Windows PowerShell 5.1 leaves $PSScriptRoot empty in param() defaults
# (windows-notes.txt, 2026-11-30).
$here = $PSScriptRoot
if (-not $here) { $here = Split-Path -Parent $MyInvocation.MyCommand.Path }
if (-not $Out) {
    $Out = Join-Path $here '..\..\chapter15\outputs\v1-month-end'
}
if (-not $Database) {
    $Database = Join-Path $here '..\CairnSystems_History.accdb'
}

$Database = (Resolve-Path $Database).Path
$first = [datetime]::ParseExact("$Month-01", 'yyyy-MM-dd', $inv)
$next = $first.AddMonths(1)
$dir = Join-Path $Out $Month
New-Item -ItemType Directory -Force $dir | Out-Null
$dir = (Resolve-Path $dir).Path

$stamp = Get-Date -Format 'yyyy-MM-dd_HHmmss'
$work = Join-Path $env:TEMP "CairnMonthEnd\$stamp"
New-Item -ItemType Directory -Force $work | Out-Null
$hash = (Get-FileHash $Database -Algorithm SHA256).Hash.ToLower()
$copy = Join-Path $work (Split-Path $Database -Leaf)
Copy-Item $Database $copy
if ((Get-FileHash $copy -Algorithm SHA256).Hash.ToLower() -ne $hash) {
    throw "the copy in $work does not match $Database"
}

$Queries = 'qryMonthEnd_Orders', 'qryMonthEnd_SalesByRep',
           'qryMonthEnd_SalesByProduct', 'qryMonthEnd_CashReceived',
           'qryMonthEnd_QuotePipeline', 'qryCommissionDetail'
$DaoType = @{ 1 = 'Yes/No'; 2 = 'Byte'; 3 = 'Integer'; 4 = 'Long'
              5 = 'Currency'; 6 = 'Single'; 7 = 'Double'; 8 = 'Date'
              10 = 'Text'; 12 = 'Memo'; 20 = 'Decimal' }

function Format-Value($v) {
    if ($null -eq $v -or $v -is [DBNull]) { return '' }
    $s = switch ($v.GetType().Name) {
        'DateTime' { $v.ToString('yyyy-MM-dd HH:mm:ss', $inv) }
        'Double'   { $v.ToString('R', $inv) }
        'Single'   { $v.ToString('R', $inv) }
        'Boolean'  { if ($v) { 'True' } else { 'False' } }
        default    { [Convert]::ToString($v, $inv) }
    }
    if ($s -eq '') { return '""' }     # empty text, not Null
    if ($s -match '[",\r\n]') { '"' + ($s -replace '"', '""') + '"' } else { $s }
}

# Writes the recordset to $path; returns its row count and column list.
function Save-Recordset($rs, [string]$path) {
    $n = $rs.Fields.Count
    $names = @(for ($i = 0; $i -lt $n; $i++) { $rs.Fields.Item($i).Name })
    $types = @(for ($i = 0; $i -lt $n; $i++) {
        $t = [int]$rs.Fields.Item($i).Type
        if ($DaoType.ContainsKey($t)) { $DaoType[$t] } else { "type $t" }
    })
    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add((($names | ForEach-Object { Format-Value $_ }) -join ','))
    $rows = 0
    while (-not $rs.EOF) {
        $vals = for ($i = 0; $i -lt $n; $i++) { Format-Value $rs.Fields.Item($i).Value }
        $lines.Add(($vals -join ','))
        $rows++
        $rs.MoveNext()
    }
    [IO.File]::WriteAllLines($path, $lines, (New-Object Text.UTF8Encoding $false))
    $cols = for ($i = 0; $i -lt $n; $i++) { "$($names[$i]) ($($types[$i]))" }
    [pscustomobject]@{ Rows = $rows; Columns = $cols }
}

$acc = $null
$report = New-Object System.Collections.Generic.List[string]
try {
    $acc = New-Object -ComObject Access.Application
    $acc.AutomationSecurity = 1     # run the copy's own code: Nz, CCur
    $acc.OpenCurrentDatabase($copy)
    # The start-up form (frmLogin) is not needed to run a query.
    for ($i = $acc.Forms.Count - 1; $i -ge 0; $i--) {
        try { $acc.DoCmd.Close(2, $acc.Forms.Item($i).Name, 2) } catch {}
    }
    $db = $acc.CurrentDb()

    $report.Add("V1 month-end, $($first.ToString('MMMM yyyy', $inv))")
    $report.Add("  file     $(Split-Path $Database -Leaf)")
    $report.Add("  sha256   $hash")
    $report.Add("  access   $($acc.Version) build $($acc.Build)")
    $report.Add("  run      $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss zzz')")
    $report.Add("  month    $($first.ToString('yyyy-MM-dd')) to " +
                "$($next.ToString('yyyy-MM-dd')), not inclusive")
    $report.Add('')

    $commission = $null
    foreach ($q in $Queries) {
        $clock = [Diagnostics.Stopwatch]::StartNew()
        if ($q -eq 'qryCommissionDetail') {
            $sql = "SELECT * FROM qryCommissionDetail " +
                   "WHERE OrderDate >= #$($first.ToString('yyyy-MM-dd'))# " +
                   "AND OrderDate < #$($next.ToString('yyyy-MM-dd'))# " +
                   "ORDER BY RepID, OrderDate, OrderNumber"
            $rs = $db.OpenRecordset($sql, 4)            # dbOpenSnapshot
        } else {
            $qd = $db.QueryDefs.Item($q)
            $qd.Parameters.Item(0).Value = $first     # the month prompt
            $rs = $qd.OpenRecordset(4)
        }
        $path = Join-Path $dir "$q.csv"
        $saved = Save-Recordset $rs $path
        $rs.Close()
        $clock.Stop()
        $report.Add(('{0,-28}{1,6} rows{2,8:0.00} s' -f $q, $saved.Rows,
                     $clock.Elapsed.TotalSeconds))
        foreach ($c in $saved.Columns) { $report.Add("    $c") }
        Write-Host ('  {0,-28}{1,6} rows' -f $q, $saved.Rows)
        if ($q -eq 'qryCommissionDetail') { $commission = $path }
    }

    # Each rep's commission for the month, summed in Decimal from the
    # CSV just written (W1's check: Carla Mendes, $25,701.07).
    $report.Add('')
    $report.Add('Commission by rep, from qryCommissionDetail.csv')
    Import-Csv $commission | Group-Object RepName | ForEach-Object {
        $sum = [decimal]0
        foreach ($r in $_.Group) { $sum += [decimal]::Parse($r.Commission, $inv) }
        [pscustomobject]@{ Rep = $_.Name; Orders = $_.Count; Sum = $sum }
    } | Sort-Object Sum -Descending | ForEach-Object {
        $report.Add(('  {0,-22}{1,5} orders{2,14}' -f $_.Rep, $_.Orders,
                     $_.Sum.ToString('#,##0.00', $inv)))
    }
} finally {
    if ($acc) {
        try { $acc.CloseCurrentDatabase() } catch {}
        try { $acc.Quit() } catch {}
        [void][Runtime.InteropServices.Marshal]::ReleaseComObject($acc)
    }
    [GC]::Collect(); [GC]::WaitForPendingFinalizers()
    if (-not $KeepTemp) {
        Start-Sleep -Seconds 2      # Access lets go of the .laccdb
        Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
    }
}

[IO.File]::WriteAllLines((Join-Path $dir 'run.txt'), $report,
                         (New-Object Text.UTF8Encoding $false))
Write-Host "Wrote $dir"
