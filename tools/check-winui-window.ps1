# The published WinUI window's menus, tools and find bar, read and pressed the way a screen reader
# reads and presses them: through UI Automation, with no key and no pointer (ADRs 11172, 11173).
#
#   pwsh tools/check-winui-window.ps1 -Window <Quorra.App.exe> -Document <file.pdf> -Shots <directory>
#
# It needs a desktop a person could sit at, which CI's Windows runner has and a shell over the network
# has not. Each line is `works:` or `WRONG:` with what was found, and any WRONG ends it with 1. The
# photographs are of the whole desktop, for a person to look at; no line rests on them.
param(
  [Parameter(Mandatory)][string]$Window,
  [Parameter(Mandatory)][string]$Document,
  [Parameter(Mandatory)][string]$Shots)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
$null = New-Item -ItemType Directory -Force -Path $Shots
$dots = [string][char]0x2026
$failed = 0

function Verdict([bool]$held, [string]$sentence, [string]$found) {
  if ($held) { Write-Host "works: $sentence -- $found" }
  else { Write-Host "WRONG: $sentence -- $found"; $script:failed++ }
}

function Shoot([string]$name) {
  try {
    $screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $picture = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
    $drawing = [System.Drawing.Graphics]::FromImage($picture)
    $drawing.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
    $picture.Save((Join-Path (Resolve-Path $Shots) "$name.png"))
  } catch {
    Write-Host "no photograph of ${name}: $($_.Exception.Message)"
  }
}

# Every element the process shows that has a name, a menu's own top-level window among them. An
# element can go away while it is read, and is then one that is not there.
function Read-Elements([int]$process) {
  $of = [System.Windows.Automation.PropertyCondition]::new(
    [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $process)
  $found = [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', $of)
  foreach ($top in $found) {
    foreach ($one in $top.FindAll('Subtree', [System.Windows.Automation.Condition]::TrueCondition)) {
      try {
        [pscustomobject]@{
          Name = $one.Current.Name
          Kind = $one.Current.ControlType.ProgrammaticName -replace '^ControlType\.', ''
          Help = $one.Current.HelpText
          Keys = $one.Current.AcceleratorKey
          Letter = $one.Current.AccessKey
          Status = $one.Current.ItemStatus
          Element = $one
        }
      } catch [System.Windows.Automation.ElementNotAvailableException] { }
    }
  }
}

# The first element that $like accepts, waited for up to $seconds; nothing where none came.
function Wait-For([int]$process, [scriptblock]$like, [int]$seconds = 30) {
  $deadline = (Get-Date).AddSeconds($seconds)
  do {
    $one = Read-Elements $process | Where-Object $like | Select-Object -First 1
    if ($one) { return $one }
    Start-Sleep -Milliseconds 500
  } while ((Get-Date) -lt $deadline)
}

# Whether the button behind which a narrow window keeps the rest of the row is whole: as wide as a
# button beside it but for a few pixels of its picture, and off the window's edge, whose row has a margin
# of 8. Where everything has room there is none.
function Test-Row([int]$process, $beside) {
  $more = Read-Elements $process | Where-Object { $_.Name -eq 'More Tools' -and $_.Kind -eq 'Button' } |
    Sort-Object { $_.Element.Current.BoundingRectangle.Top } | Select-Object -First 1
  if (-not $more) { return @{ Whole = $true; Found = 'everything has room' } }
  $at = $more.Element.Current.BoundingRectangle
  $wide = $beside.Element.Current.BoundingRectangle.Width
  $of = [System.Windows.Automation.PropertyCondition]::new(
    [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $process)
  $edge = [System.Windows.Automation.AutomationElement]::RootElement.FindFirst('Children', $of).Current.BoundingRectangle.Right
  @{ Whole = $at.Width -ge $wide - 4 -and $at.Right -le $edge - 10
     Found = "$($at.Width) wide beside $wide, from $($at.Left) to $($at.Right) in a window to $edge" }
}

function Get-Pattern($one, $pattern) { $one.Element.GetCurrentPattern($pattern::Pattern) }

function Start-Window([string[]]$words) {
  $given = @{ FilePath = (Resolve-Path $Window).Path; PassThru = $true }
  if ($words) { $given.ArgumentList = $words }
  $started = Start-Process @given
  $null = $started.Handle
  $started
}

$expand = [System.Windows.Automation.ExpandCollapsePattern]
$invoke = [System.Windows.Automation.InvokePattern]
$value = [System.Windows.Automation.ValuePattern]

$shown = Start-Window "`"$((Resolve-Path $Document).Path)`""
try {
  $file = Wait-For $shown.Id { $_.Name -eq 'File' -and $_.Kind -eq 'MenuItem' } 120
  Verdict ($null -ne $file -and $file.Letter -match 'F') 'a menu bar has File, opened by Alt and F' "$($file.Kind) $($file.Letter)"
  $next = Wait-For $shown.Id { $_.Name -eq 'Next Page' -and $_.Kind -eq 'Button' }
  Verdict ($null -ne $next -and $next.Help) 'the row has a button Next Page that says what it does' "$($next.Help)"
  $page = Wait-For $shown.Id { $_.Name -eq 'Page' -and $_.Kind -eq 'Edit' }
  Verdict ($null -ne $page) 'the row has a field for the page' "$($page.Help)"
  $row = Test-Row $shown.Id $next
  Verdict $row.Whole 'the row ends inside the window' $row.Found
  Shoot 'window'

  if ($file) {
    (Get-Pattern $file $expand).Expand()
    $open = Wait-For $shown.Id { $_.Name -eq "Open$dots" -and $_.Kind -eq 'MenuItem' }
    Verdict ($null -ne $open -and $open.Keys -eq 'Ctrl+O') 'File holds Open, by Ctrl+O' "$($open.Kind) $($open.Keys)"
    $copy = Wait-For $shown.Id { $_.Name -eq "Save a Copy$dots" -and $_.Kind -eq 'MenuItem' }
    Verdict ($null -ne $copy -and $copy.Keys -eq 'Ctrl+Shift+S') 'File holds Save a Copy, by Ctrl+Shift+S' "$($copy.Kind) $($copy.Keys)"
    Shoot 'file-menu'
    (Get-Pattern $file $expand).Collapse()
  }

  $help = Wait-For $shown.Id { $_.Name -eq 'Help' -and $_.Kind -eq 'MenuItem' }
  if ($help) { (Get-Pattern $help $expand).Expand() }
  $list = Wait-For $shown.Id { $_.Name -eq "Find a Command$dots" -and $_.Kind -eq 'MenuItem' }
  if ($list) { (Get-Pattern $list $invoke).Invoke() }
  $plainly = Wait-For $shown.Id { $_.Name -like 'The list of commands is not in this window yet*' }
  Verdict ($null -ne $plainly) 'Help holds Find a Command, which says that its list is not there yet' "$($list.Keys): $($plainly.Name)"

  $find = Wait-For $shown.Id { $_.Name -eq "Find$dots" -and $_.Kind -eq 'Button' }
  if ($find) { (Get-Pattern $find $invoke).Invoke() }
  $words = Wait-For $shown.Id { $_.Name -eq 'Find in document' -and $_.Kind -eq 'Edit' }
  Verdict ($null -ne $words) 'Find in the row shows a bar with a field' "$($words.Kind)"
  if ($words) {
    (Get-Pattern $words $value).SetValue('a word no page of this has')
    $none = Wait-For $shown.Id { $_.Name -like 'Not on page 1*' }
    Verdict ($null -ne $none) 'a word not on the page is said at once' "$($none.Name)"
    $on = Wait-For $shown.Id { $_.Name -eq 'Next' -and $_.Kind -eq 'Button' }
    if ($on) { (Get-Pattern $on $invoke).Invoke() }
    $nowhere = Wait-For $shown.Id { $_.Name -eq 'Not in this document' }
    Verdict ($null -ne $nowhere) 'a word nowhere is said plainly' "$($nowhere.Name)"
    Shoot 'find'
  }
} finally {
  if (-not $shown.HasExited) { Stop-Process -Id $shown.Id -Force }
}

$empty = Start-Window @()
try {
  $said = Wait-For $empty.Id { $_.Name -like 'No document is open*' } 120
  Verdict ($null -ne $said) 'a window without a document says how to open one' "$($said.Name)"
  # A button that stands in the row however narrow the window: one behind *more* is no element.
  $next = Wait-For $empty.Id { $_.Name -eq 'Next Page' -and $_.Kind -eq 'Button' }
  Verdict ($next.Status -eq 'Unavailable' -and $next.Help -like 'No document is open*') `
    'and a command that needs one says why it cannot be used' "$($next.Kind) $($next.Status): $($next.Help)"
  $row = Test-Row $empty.Id $next
  Verdict $row.Whole 'its row ends inside the window too' $row.Found
  Shoot 'no-document'
} finally {
  if (-not $empty.HasExited) { Stop-Process -Id $empty.Id -Force }
}
if ($failed -gt 0) { Write-Host "$failed line(s) WRONG"; exit 1 }
exit 0
