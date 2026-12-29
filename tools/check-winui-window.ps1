# The published WinUI window's menus, tools in both forms, list of commands and find bar, read and
# pressed the way a screen reader reads and presses them: through UI Automation, with no pointer (ADRs
# 11172, 11173, 11204, 11205). Keys are typed only where a key is what is asked about: the letters of Alt,
# Alt+Q and Enter in the list.
#
#   pwsh tools/check-winui-window.ps1 -Window <Quorra.App.exe> -Document <file.pdf> -Shots <directory>
#
# It needs a desktop a person could sit at, which CI's Windows runner has and a shell over the network
# has not. Each line is `works:` or `WRONG:` with what was found, and any WRONG ends it with 1. The
# photographs are of the whole desktop, for a person to look at; no line rests on them. For those in dark,
# with text of twice the size and in high contrast it changes this account's settings, and puts back
# what was there.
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

# Some lines that belong together. What stops them short is one line WRONG, and those after them go on.
function Step([string]$about, [scriptblock]$lines) {
  try { & $lines }
  catch { Verdict $false $about "stopped at line $($_.InvocationInfo.ScriptLineNumber): $($_.Exception.Message)" }
}

function Shoot([string]$name) {
  # What was just asked for is drawn, and a menu's own movement is over.
  Start-Sleep -Milliseconds 800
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
    # A menu or a tip is such a window, and closes when it likes.
    $within = try { $top.FindAll('Subtree', [System.Windows.Automation.Condition]::TrueCondition) }
    catch [System.Windows.Automation.ElementNotAvailableException] { @() }
    foreach ($one in $within) {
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
function Wait-For([int]$process, [scriptblock]$like, [int]$seconds = 12) {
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
  $edge = (Get-Window $process).Element.Current.BoundingRectangle.Right
  @{ Whole = $at.Width -ge $wide - 4 -and $at.Right -le $edge - 10
     Found = "$($at.Width) wide beside $wide, from $($at.Left) to $($at.Right) in a window to $edge" }
}

# A pattern of an element, or an exception that names both, which Step makes a line of.
function Get-Pattern($one, $pattern) {
  if ($null -eq $one) { throw "there is no element to ask for $($pattern.Name)" }
  $given = $null
  if (-not $one.Element.TryGetCurrentPattern($pattern::Pattern, [ref]$given)) {
    $has = ($one.Element.GetSupportedPatterns() | ForEach-Object ProgrammaticName) -join ', '
    throw "$($one.Kind) '$($one.Name)' has no $($pattern.Name), but $has"
  }
  $given
}

# Presses a button or a menu's row, as a screen reader does.
function Press($one) { (Get-Pattern $one $invoke).Invoke() }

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

$selection = [System.Windows.Automation.SelectionItemPattern]
$transform = [System.Windows.Automation.TransformPattern]

function Get-Window([int]$process) {
  $of = [System.Windows.Automation.PropertyCondition]::new(
    [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $process)
  # A menu or a tip can be a window of its own beside it, which cannot be given a size.
  $given = $null
  $own = [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', $of) |
    Where-Object {
      try { $_.TryGetCurrentPattern($transform::Pattern, [ref]$given) -and $given.Current.CanResize }
      catch [System.Windows.Automation.ElementNotAvailableException] { $false }
    } |
    Select-Object -First 1
  if ($null -eq $own) { throw 'the window is not there' }
  @{ Element = $own; Name = $own.Current.Name; Kind = 'Window' }
}

function Set-Size([int]$process, [int]$wide, [int]$high) {
  $pattern = Get-Pattern (Get-Window $process) $transform
  $pattern.Move(0, 0)
  $pattern.Resize($wide, $high)
  Start-Sleep -Seconds 1
}

# Whether every button, tab and field ends inside the window.
function Test-Inside([int]$process) {
  $edge = (Get-Window $process).Element.Current.BoundingRectangle.Right
  $kinds = 'Button', 'TabItem', 'Edit', 'ComboBox', 'SplitButton'
  $past = @(Read-Elements $process | Where-Object { $_.Kind -in $kinds } | Where-Object {
      $at = $_.Element.Current.BoundingRectangle
      -not $at.IsEmpty -and $at.Right -gt $edge })
  @{ Whole = $past.Count -eq 0; Found = "a window to $edge; past it: $(($past | ForEach-Object Name) -join ', ')" }
}

function Get-Tab([int]$process, [string]$name) {
  Wait-For $process { $_.Name -eq $name -and $_.Kind -eq 'TabItem' }
}

function Test-Chosen($tab) { $null -ne $tab -and (Get-Pattern $tab $selection).Current.IsSelected }

# Keys go to the window that has the keyboard, which is made this one.
function Send-Keys([int]$process, [string]$keys) {
  (Get-Window $process).Element.SetFocus()
  [System.Windows.Forms.SendKeys]::SendWait($keys)
  Start-Sleep -Milliseconds 700
}

# The window at its widest shows what a person's own shows; the runner's desktop starts at 1024.
if (Get-Command Set-DisplayResolution -ErrorAction SilentlyContinue) {
  try { Set-DisplayResolution -Width 1600 -Height 900 -Force } catch { Write-Host "the desktop keeps its size: $($_.Exception.Message)" }
}
$desktop = [System.Windows.Forms.SystemInformation]::VirtualScreen
$wide = [Math]::Min($desktop.Width, 1400)
Write-Host "the desktop is $($desktop.Width) by $($desktop.Height)"

# What has the keyboard, for the lines that say what was typed.
function Get-Focus {
  try {
    $at = [System.Windows.Automation.AutomationElement]::FocusedElement.Current
    "$($at.ControlType.ProgrammaticName -replace '^ControlType\.', '') '$($at.Name)'"
  } catch { "nothing that can be read: $($_.Exception.Message)" }
}

# The words in the page's field, and what has the keyboard.
function Read-Page([int]$process) {
  $field = Wait-For $process { $_.Name -eq 'Page' -and $_.Kind -eq 'Edit' }
  @{ Words = (Get-Pattern $field $value).Current.Value; Focus = Get-Focus; Field = $field }
}

function Test-Tab([int]$process, [string]$name) { Test-Chosen (Get-Tab $process $name) }

# Opens a menu, looks at its rows, and closes it whatever came of that.
function Read-Menu($title, [scriptblock]$then) {
  $menu = Get-Pattern $title $expand
  $menu.Expand()
  try { & $then } finally { $menu.Collapse() }
}

$shown = Start-Window "`"$((Resolve-Path $Document).Path)`""
$id = $shown.Id
try {
  Step 'the window begins with a ribbon' {
    $read = Wait-For $id { $_.Name -eq 'Read' -and $_.Kind -eq 'TabItem' } 120
    Verdict ((Test-Chosen $read) -and $read.Letter -match 'R' -and $read.Help) `
      'the window begins with a ribbon, whose tab Read is chosen and has the letter R' "$($read.Kind) $($read.Letter): $($read.Help)"
    # The title bar has a menu of its own, System, in every window.
    $bar = Read-Elements $id | Where-Object { $_.Kind -eq 'MenuItem' -and $_.Name -eq 'File' } | Select-Object -First 1
    Verdict ($null -eq $bar) 'and no menu bar above it' "$(if ($bar) { 'a menu File' } else { 'no menu File' })"
  }
  Shoot 'ribbon-first'
  Step 'the ribbon in a wide window' {
    Set-Size $id $wide 760
    $group = Wait-For $id { $_.Name -eq 'Page' -and $_.Kind -eq 'ToolBar' }
    Verdict ($null -ne $group) 'its groups are toolbars with names' "$($group.Kind) $($group.Name)"
    $next = Wait-For $id { $_.Name -eq 'Next Page' -and $_.Kind -eq 'Button' }
    Verdict ($null -ne $next -and $next.Help) 'the ribbon has a button Next Page that says what it does' "$($next.Help)"
    $page = Wait-For $id { $_.Name -eq 'Page' -and $_.Kind -eq 'Edit' }
    Verdict ($null -ne $page) 'the ribbon has a field for the page' "$($page.Help)"
    $inside = Test-Inside $id
    Verdict $inside.Whole 'the ribbon ends inside a wide window' $inside.Found
  }
  Shoot 'ribbon-wide'

  Step 'the menu File of the ribbon' {
    $file = Wait-For $id { $_.Name -eq 'File' -and $_.Kind -ne 'MenuItem' }
    Verdict ($null -ne $file -and $file.Letter -match 'F') 'File stands before the tabs, by the letter F' "$($file.Kind) $($file.Letter)"
    Read-Menu $file {
      $open = Wait-For $id { $_.Name -eq "Open$dots" -and $_.Kind -eq 'MenuItem' }
      Verdict ($null -ne $open -and $open.Keys -eq 'Ctrl+O') 'File holds Open, by Ctrl+O' "$($open.Kind) $($open.Keys)"
      $copy = Wait-For $id { $_.Name -eq "Save a Copy$dots" -and $_.Kind -eq 'MenuItem' }
      Verdict ($null -ne $copy -and $copy.Keys -eq 'Ctrl+Shift+S') 'File holds Save a Copy, by Ctrl+Shift+S' "$($copy.Kind) $($copy.Keys)"
      Shoot 'ribbon-file'
    }
  }

  Step 'the tab Comment' {
    (Get-Pattern (Get-Tab $id 'Comment') $selection).Select()
    $words = Wait-For $id { $_.Name -eq 'Words' -and $_.Kind -eq 'ToolBar' }
    Verdict ($null -ne $words -and (Test-Tab $id 'Comment') -and -not (Test-Tab $id 'Read')) `
      'the tab Comment shows its own groups, and is the one chosen' "$($words.Kind) $($words.Name)"
  }
  Shoot 'ribbon-comment'

  Step 'the letters of Alt' {
    Send-Keys $id '%'
    Shoot 'letters'
    Send-Keys $id 'r'
    $chosen = Test-Tab $id 'Read'
    Verdict $chosen 'Alt and then R opens the tab Read' "Read chosen: $chosen"
    Shoot 'letters-read'
    Send-Keys $id '{ESC}{ESC}{ESC}'
  }

  # What is being typed goes along when the form changes.
  Step 'the change to the plain row' {
    $page = Wait-For $id { $_.Name -eq 'Page' -and $_.Kind -eq 'Edit' }
    $page.Element.SetFocus()
    (Get-Pattern $page $value).SetValue('7')
    Start-Sleep -Milliseconds 300
    $before = Read-Page $id
    $small = Wait-For $id { $_.Name -eq 'Small in One Row' -and $_.Kind -eq 'Button' }
    Verdict ($null -ne $small) 'the ribbon ends in a button for the plain row' "$($small.Help)"
    Press $small
    $file = Wait-For $id { $_.Name -eq 'File' -and $_.Kind -eq 'MenuItem' }
    $tab = Read-Elements $id | Where-Object { $_.Kind -eq 'TabItem' -and $_.Name -eq 'Read' } | Select-Object -First 1
    Verdict ($null -ne $file -and $file.Letter -match 'F' -and $null -eq $tab) `
      'in the plain row the menu bar is back, with File by Alt and F, and the tabs are gone' "$($file.Kind) $($file.Letter)"
    Start-Sleep -Seconds 1
    $after = Read-Page $id
    Verdict ($after.Words -eq '7') 'the page number being typed is still there' `
      "'$($before.Words)' with the keyboard at $($before.Focus) before, '$($after.Words)' at $($after.Focus) after"
    Verdict ($after.Focus -eq "Edit 'Page'") 'and the keyboard is in it, to go on typing' $after.Focus
  }
  Step 'the row in a wide window' {
    $next = Wait-For $id { $_.Name -eq 'Next Page' -and $_.Kind -eq 'Button' }
    Verdict ($null -ne $next -and $next.Help) 'the row has a button Next Page that says what it does' "$($next.Help)"
    $row = Test-Row $id $next
    Verdict $row.Whole 'the row ends inside the window' $row.Found
  }
  Shoot 'row-wide'

  Step 'the menu File of the menu bar' {
    Read-Menu (Wait-For $id { $_.Name -eq 'File' -and $_.Kind -eq 'MenuItem' }) {
      $open = Wait-For $id { $_.Name -eq "Open$dots" -and $_.Kind -eq 'MenuItem' }
      Verdict ($null -ne $open -and $open.Keys -eq 'Ctrl+O') 'the menu File holds Open, by Ctrl+O' "$($open.Kind) $($open.Keys)"
      Shoot 'file-menu'
    }
    Start-Sleep -Milliseconds 500
    $after = Read-Page $id
    Verdict ($after.Words -eq '7') 'a menu opened and closed leaves what is typed' "'$($after.Words)' with the keyboard at $($after.Focus)"
    $after.Field.Element.SetFocus()
    [System.Windows.Forms.SendKeys]::SendWait('{ESC}')
    Start-Sleep -Milliseconds 500
    $after = Read-Page $id
    Verdict ($after.Words -eq '1') 'Escape gives it up, and the field says which page is shown' "'$($after.Words)' with the keyboard at $($after.Focus)"
  }

  Step 'the find bar' {
    # A narrow desktop has the button behind the row's last one.
    $find = Wait-For $id { $_.Name -eq "Find$dots" -and $_.Kind -eq 'Button' } 3
    if ($find) { Press $find }
    else {
      Press (Wait-For $id { $_.Name -eq 'More Tools' -and $_.Kind -eq 'Button' })
      Press (Wait-For $id { $_.Name -eq "Find$dots" -and $_.Kind -eq 'MenuItem' })
    }
    $words = Wait-For $id { $_.Name -eq 'Find in document' -and $_.Kind -eq 'Edit' }
    Verdict ($null -ne $words) 'Find in the row shows a bar with a field' "$($words.Kind)"
    (Get-Pattern $words $value).SetValue('a word no page of this has')
    $none = Wait-For $id { $_.Name -like 'Not on page 1*' }
    Verdict ($null -ne $none) 'a word not on the page is said at once' "$($none.Name)"
    Press (Wait-For $id { $_.Name -eq 'Next' -and $_.Kind -eq 'Button' })
    $nowhere = Wait-For $id { $_.Name -eq 'Not in this document' }
    Verdict ($null -ne $nowhere) 'a word nowhere is said plainly' "$($nowhere.Name)"
  }
  Shoot 'find'

  Step 'the row in a narrow window' {
    Set-Size $id 560 700
    # The row's first button, which a narrow window keeps.
    $first = Wait-For $id { $_.Name -eq 'Side Panel' -and $_.Kind -eq 'Button' }
    $row = Test-Row $id $first
    Verdict $row.Whole 'the row ends inside a narrow window' $row.Found
    $inside = Test-Inside $id
    Verdict $inside.Whole 'and so does the find bar' $inside.Found
    Shoot 'row-narrow'
    # The title bar's button to close the window has the same name.
    $beside = Wait-For $id { $_.Name -eq 'Find in document' -and $_.Kind -eq 'Edit' }
    $level = $beside.Element.Current.BoundingRectangle.Top
    Press (Wait-For $id { $_.Name -eq 'Close' -and $_.Kind -eq 'Button' -and [Math]::Abs($_.Element.Current.BoundingRectangle.Top - $level) -lt 12 })
    # The page has the keyboard once the bar has gone, and a menu opened before that would close again.
    $gone = $false
    for ($look = 0; $look -lt 20 -and -not $gone; $look++) {
      Start-Sleep -Milliseconds 300
      $gone = -not (Read-Elements $id | Where-Object { $_.Name -eq 'Find in document' -and $_.Kind -eq 'Edit' })
    }
    Verdict $gone 'Close puts the find bar away' "gone: $gone"
    Start-Sleep -Milliseconds 500
  }

  # From the menu, in a window with no room for the field beside the tools: the list has its own.
  Step 'the list of commands' {
    (Get-Pattern (Wait-For $id { $_.Name -eq 'Help' -and $_.Kind -eq 'MenuItem' }) $expand).Expand()
    $list = Wait-For $id { $_.Name -eq "Find a Command$dots" -and $_.Kind -eq 'MenuItem' }
    Verdict ($list.Keys -eq 'Alt+Q') 'Help holds Find a Command, by Alt+Q' "$($list.Kind) $($list.Keys)"
    Press $list
    $asks = Wait-For $id { $_.Name -eq 'Find a Command' -and $_.Kind -eq 'Edit' }
    Verdict ($null -ne $asks) 'which shows a field' "$($asks.Kind)"
    (Get-Pattern $asks $value).SetValue('a word no command has')
    $none = Wait-For $id { $_.Name -like 'No command*' }
    Verdict ($null -ne $none) 'a word of no command is said plainly' "$($none.Name)"
    (Get-Pattern $asks $value).SetValue('save a copy')
    $found = Wait-For $id { $_.Name -eq "Save a Copy$dots" -and $_.Kind -eq 'ListItem' }
    Verdict ($null -ne $found -and $found.Help) 'a command is found by its words, with the way to it' "$($found.Kind): $($found.Help)"
  }
  Shoot 'commands-narrow'
  Step 'a command done from the list' {
    $asks = Wait-For $id { $_.Name -eq 'Find a Command' -and $_.Kind -eq 'Edit' }
    (Get-Pattern $asks $value).SetValue('large with words')
    $large = Wait-For $id { $_.Name -eq 'Large with Words' -and $_.Kind -eq 'ListItem' }
    $asks.Element.SetFocus()
    [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
    $one = Wait-For $id { $_.Name -like 'Tools: *' -and $_.Kind -eq 'Button' }
    Verdict ($null -ne $large -and $null -ne $one) `
      'Enter does the command found: the ribbon is back, its tabs one button in a narrow window' "$($one.Kind) $($one.Name)"
  }
  Step 'the ribbon in a narrow window' {
    # The lines below are about the ribbon, whether or not the list brought it back.
    $large = Read-Elements $id | Where-Object { $_.Name -eq 'Large with Words' -and $_.Kind -eq 'Button' } | Select-Object -First 1
    if ($large) { Press $large }
    $inside = Test-Inside $id
    Verdict $inside.Whole 'the ribbon ends inside a narrow window' $inside.Found
  }
  Shoot 'ribbon-narrow'
  Step 'the ribbon in a window between' {
    Set-Size $id 900 700
    $inside = Test-Inside $id
    Verdict $inside.Whole 'and inside one between' $inside.Found
  }
  Shoot 'ribbon-between'
  Step 'the list by its keys' {
    Set-Size $id $wide 760
    Send-Keys $id '%q'
    $asks = Wait-For $id { $_.Name -eq 'Find a Command' -and $_.Kind -eq 'Edit' }
    $list = Wait-For $id { $_.Name -eq 'Commands' -and $_.Kind -eq 'List' }
    # The side panel's rows are items of a list too, and have no help.
    $line = Wait-For $id { $_.Kind -eq 'ListItem' -and $_.Help }
    Verdict ($null -ne $asks -and $null -ne $list -and $null -ne $line) 'Alt+Q shows the list of commands' "$($line.Name): $($line.Help)"
  }
  Shoot 'commands-wide'
} finally {
  if (-not $shown.HasExited) { Stop-Process -Id $id -Force }
  else { Verdict $false 'the window is still there at the end' "it exited with $($shown.ExitCode)" }
}

$empty = Start-Window @()
$id = $empty.Id
try {
  Step 'a window without a document' {
    $said = Wait-For $id { $_.Name -like 'No document is open*' } 120
    Verdict ($null -ne $said) 'a window without a document says how to open one' "$($said.Name)"
    $next = Wait-For $id { $_.Name -eq 'Next Page' -and $_.Kind -eq 'Button' }
    Verdict ($next.Status -eq 'Unavailable' -and $next.Help -like 'No document is open*') `
      'and a command that needs one says why it cannot be used' "$($next.Kind) $($next.Status): $($next.Help)"
    $inside = Test-Inside $id
    Verdict $inside.Whole 'its tools end inside the window too' $inside.Found
    (Get-Pattern (Get-Tab $id 'Comment') $selection).Select()
    $chosen = Test-Tab $id 'Comment'
    Verdict $chosen 'and its tabs open' "Comment chosen: $chosen"
  }
  Shoot 'no-document'
} finally {
  if (-not $empty.HasExited) { Stop-Process -Id $id -Force }
}

# The looks a person can choose in Windows: photographs of the ribbon, its letters, the list and the row
# in each, and one line, since a look is judged by looking.
function Show-Look([string]$look) {
  $window = Start-Window "`"$((Resolve-Path $Document).Path)`""
  $id = $window.Id
  try {
    Step "the ribbon in $look" {
      # The window may begin so narrow for its text that its tabs are one button.
      $null = Wait-For $id { $_.Kind -eq 'TabItem' -or $_.Name -like 'Tools: *' } 60
      Set-Size $id $wide 760
      $tab = Wait-For $id { ($_.Kind -eq 'TabItem' -and $_.Name -eq 'Read') -or $_.Name -eq 'Tools: Read' }
      Verdict ($null -ne $tab) "the ribbon has its tabs in $look, or the button for them" "$($tab.Kind) $($tab.Name)"
      $inside = Test-Inside $id
      Verdict $inside.Whole "the ribbon ends inside the window in $look" $inside.Found
    }
    Shoot "$look-ribbon"
    Step "the letters in $look" {
      Send-Keys $id '%'
      Send-Keys $id 'r'
      Shoot "$look-letters"
      Send-Keys $id '{ESC}{ESC}{ESC}'
    }
    Step "the list in $look" { Send-Keys $id '%q' }
    Shoot "$look-commands"
    Step "the row in $look" {
      Press (Wait-For $id { $_.Name -eq 'Small in One Row' -and $_.Kind -eq 'Button' })
      $null = Wait-For $id { $_.Name -eq 'File' -and $_.Kind -eq 'MenuItem' }
    }
    Shoot "$look-row"
  } finally {
    if (-not $window.HasExited) { Stop-Process -Id $id -Force }
  }
}

# A setting changed for one look and put back, taken away again where there was none.
function Use-Setting([string]$key, [string]$name, [int]$is, [scriptblock]$then) {
  if (-not (Test-Path $key)) { $null = New-Item -Path $key -Force }
  $was = (Get-ItemProperty -Path $key).$name
  Set-ItemProperty -Path $key -Name $name -Value $is -Type DWord
  try { & $then } finally {
    if ($null -eq $was) { Remove-ItemProperty -Path $key -Name $name }
    else { Set-ItemProperty -Path $key -Name $name -Value $was -Type DWord }
  }
}

Step 'the dark theme' {
  Use-Setting 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' 'AppsUseLightTheme' 0 { Show-Look 'dark' }
}
Step 'text of twice the size' {
  Use-Setting 'HKCU:\Software\Microsoft\Accessibility' 'TextScaleFactor' 200 { Show-Look 'large-text' }
}

Step 'high contrast' {
  Add-Type -Namespace Quorra -Name Contrast -MemberDefinition @'
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
public struct HighContrast { public uint Size; public uint Flags; public IntPtr Scheme; }
[DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
static extern bool SystemParametersInfoW(uint action, uint size, ref HighContrast about, uint how);
// SPI_GETHIGHCONTRAST, SPI_SETHIGHCONTRAST and HCF_HIGHCONTRASTON.
public static bool Set(bool on) {
  var now = new HighContrast();
  now.Size = (uint)Marshal.SizeOf(typeof(HighContrast));
  if (!SystemParametersInfoW(0x42, now.Size, ref now, 0)) return false;
  now.Flags = on ? now.Flags | 1u : now.Flags & ~1u;
  return SystemParametersInfoW(0x43, now.Size, ref now, 2);
}
'@
  if ([Quorra.Contrast]::Set($true)) {
    try {
      Start-Sleep -Seconds 3
      Show-Look 'high-contrast'
    } finally { $null = [Quorra.Contrast]::Set($false) }
  } else { Write-Host 'this desktop has no high contrast to turn on' }
}

if ($failed -gt 0) { Write-Host "$failed line(s) WRONG"; exit 1 }
exit 0
