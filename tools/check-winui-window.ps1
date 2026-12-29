# The published WinUI window's menus, tools in both forms, list of commands and find bar, read and
# pressed the way a screen reader reads and presses them: through UI Automation, with no pointer (ADRs
# 11172, 11173, 11204, 11205). Keys are typed only where a key is what is asked about: the letters of Alt,
# Alt+Q and Enter in the list. The menu under the pointer (ADR 11232) is asked for with the pointer, with
# its keys and with a finger, on a small document this script writes.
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

# The hand: the pointer, the menu key, which SendKeys has no name for, and one finger.
Add-Type -Namespace Quorra -Name Hand -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] static extern void mouse_event(uint what, int x, int y, uint data, UIntPtr extra);
[DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint what, UIntPtr extra);
[DllImport("user32.dll", SetLastError = true)] static extern bool InitializeTouchInjection(uint most, uint shows);
[DllImport("user32.dll", SetLastError = true)] static extern bool InjectTouchInput(uint count, ref Touch touch);
[StructLayout(LayoutKind.Sequential)] public struct Spot { public int X, Y; }
[StructLayout(LayoutKind.Sequential)] public struct Room { public int Left, Top, Right, Bottom; }
[StructLayout(LayoutKind.Sequential)] public struct Touch {
  public uint Kind, Id, Frame, Flags;
  public IntPtr Device, Target;
  public Spot At, AtFine, AtRaw, AtRawFine;
  public uint Time, History; public int Data; public uint Keys; public ulong Counter; public uint Change;
  public uint TouchFlags, TouchMask; public Room Contact, ContactRaw; public uint Orientation, Pressure;
}
public static void Click(int x, int y, bool right) {
  SetCursorPos(x, y);
  System.Threading.Thread.Sleep(150);
  mouse_event(right ? 0x8u : 0x2u, 0, 0, 0, UIntPtr.Zero);
  System.Threading.Thread.Sleep(80);
  mouse_event(right ? 0x10u : 0x4u, 0, 0, 0, UIntPtr.Zero);
}
public static void MenuKey() {
  keybd_event(0x5D, 0, 1, UIntPtr.Zero);
  keybd_event(0x5D, 0, 3, UIntPtr.Zero);
}
// A finger down at a point for `rests` milliseconds, or the number of Windows' refusal.
public static int Rest(int x, int y, int rests) {
  if (!InitializeTouchInjection(1, 3)) return Marshal.GetLastWin32Error();
  var touch = new Touch();
  touch.Kind = 2;
  touch.At.X = x; touch.At.Y = y;
  touch.TouchMask = 1;
  touch.Contact.Left = x - 2; touch.Contact.Right = x + 2; touch.Contact.Top = y - 2; touch.Contact.Bottom = y + 2;
  touch.Flags = 0x10006;
  if (!InjectTouchInput(1, ref touch)) return Marshal.GetLastWin32Error();
  touch.Flags = 0x20006;
  for (int gone = 0; gone < rests; gone += 50) {
    System.Threading.Thread.Sleep(50);
    if (!InjectTouchInput(1, ref touch)) return Marshal.GetLastWin32Error();
  }
  touch.Flags = 0x40000;
  return InjectTouchInput(1, ref touch) ? 0 : Marshal.GetLastWin32Error();
}
'@

# Two pages of 700 by 300 points. On the first a line of words, a link to the second, a square somebody
# drew, a field for text and a box to tick; the rest of it is empty. The things without words of their own
# have none, so that marking every word marks the line alone.
function New-Document([string]$path) {
  $words = 'BT /F0 24 Tf 60 240 Td (harbour lights over the water) Tj ET'
  $tick = '<< /Type /XObject /Subtype /Form /BBox [0 0 25 25] /Length 0 >>' + "`nstream`n`nendstream"
  $objects = @(
    '<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [9 0 R 10 0 R] /DA (/F0 12 Tf 0 g) /DR << /Font << /F0 6 0 R >> >> >> >>'
    '<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>'
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Contents 5 0 R /Resources << /Font << /F0 6 0 R >> >> /Annots [7 0 R 8 0 R 9 0 R 10 0 R] >>'
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Resources << >> >>'
    "<< /Length $($words.Length) >>`nstream`n$words`nendstream"
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>'
    '<< /Type /Annot /Subtype /Link /Rect [60 160 260 190] /C [0 0 1] /Dest [4 0 R /Fit] >>'
    '<< /Type /Annot /Subtype /Square /Rect [320 160 420 190] /C [1 0 0] /IC [1 0.8 0.8] /F 4 >>'
    '<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /Rect [60 80 260 110] /P 3 0 R >>'
    '<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /F 4 /Rect [320 80 345 105] /P 3 0 R /AS /Off /AP << /N << /Yes 11 0 R /Off 11 0 R >> >> >>'
    $tick)
  $file = "%PDF-1.7`n"
  $table = "xref`n0 $($objects.Count + 1)`n0000000000 65535 f `n"
  for ($at = 0; $at -lt $objects.Count; $at++) {
    $table += '{0:d10} 00000 n ' -f $file.Length + "`n"
    $file += "$($at + 1) 0 obj`n$($objects[$at])`nendobj`n"
  }
  $file += "${table}trailer`n<< /Size $($objects.Count + 1) /Root 1 0 R >>`nstartxref`n$($file.Length)`n%%EOF`n"
  [IO.File]::WriteAllText($path, $file, [Text.Encoding]::ASCII)
}
$things = Join-Path ([IO.Path]::GetTempPath()) 'quorra-under-the-pointer.pdf'
New-Document $things

# Where a point of that page is on the screen, from the field's own corners: a control stands exactly over
# its rectangle.
function Get-Spot([int]$process, [double]$x, [double]$y) {
  $field = Wait-For $process { $_.Name -eq 'name' -and $_.Kind -eq 'Edit' } 60
  if ($null -eq $field) { throw 'the page has no field to measure from' }
  $at = $field.Element.Current.BoundingRectangle
  $size = $at.Width / 200
  @{ X = [int]($at.Left + ($x - 60) * $size); Y = [int]($at.Top + (110 - $y) * $size) }
}

# A press of the mouse at a point of that page: the left button, or the right one.
function Push([int]$process, [double]$x, [double]$y, [switch]$Right) {
  $spot = Get-Spot $process $x $y
  [Quorra.Hand]::Click($spot.X, $spot.Y, [bool]$Right)
  Start-Sleep -Milliseconds 600
}

# Keys to whatever has the keyboard in the window in front, which a press on the page has just decided.
function Type-Keys([string]$keys) {
  [System.Windows.Forms.SendKeys]::SendWait($keys)
  Start-Sleep -Milliseconds 600
}

# The menu that is open under a name: its lines, and where it is.
function Read-Under([int]$process, [string]$name, [int]$seconds = 6) {
  $menu = Wait-For $process { $_.Name -eq $name } $seconds
  if ($null -eq $menu) {
    $open = Read-Elements $process | Where-Object { $_.Name -like 'For *' -or $_.Kind -eq 'Menu' } | ForEach-Object { "$($_.Kind) '$($_.Name)'" }
    return @{ There = $false; Lines = @(); Found = "no menu '$name'; there are: $($open -join ', ')" }
  }
  $within = $menu.Element.FindAll('Subtree', [System.Windows.Automation.Condition]::TrueCondition)
  $lines = @(foreach ($one in $within) {
      try {
        $kind = $one.Current.ControlType.ProgrammaticName -replace '^ControlType\.', ''
        if ($kind -in 'MenuItem', 'Button' -and $one.Current.Name) {
          [pscustomobject]@{ Name = $one.Current.Name; Kind = $kind; Keys = $one.Current.AcceleratorKey; Element = $one }
        }
      } catch [System.Windows.Automation.ElementNotAvailableException] { }
    })
  @{ There = $true; Lines = $lines; Room = $menu.Element.Current.BoundingRectangle
     Found = "$($menu.Kind) '$name': $(($lines | ForEach-Object { "$($_.Name) $($_.Keys)".Trim() }) -join ', ')" }
}

function Test-Lines($menu, [string[]]$wanted) {
  $has = @($menu.Lines | ForEach-Object Name)
  $menu.There -and -not ($wanted | Where-Object { $_ -notin $has })
}

function Get-Line($menu, [string]$name) { $menu.Lines | Where-Object Name -eq $name | Select-Object -First 1 }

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

# The menu under the pointer, and the size's field, on the document with a thing of each kind.
$under = Start-Window "`"$things`""
$id = $under.Id
try {
  Step 'the document for the menus' {
    $null = Wait-For $id { $_.Name -eq 'Read' -and $_.Kind -eq 'TabItem' } 120
    Set-Size $id $wide 760
    $spot = Get-Spot $id 600 40
    Verdict $true 'the page has a thing of each kind' "its empty corner is at $($spot.X), $($spot.Y)"
  }
  Step 'the menu of the empty page' {
    Push $id 600 40
    Push $id 600 40 -Right
    $menu = Read-Under $id 'For the page'
    Verdict (Test-Lines $menu 'Select All', 'Text Box', 'Fit Page', 'Fit Width', 'Rotate View Left', 'Rotate View Right') 'a right click on the empty page offers what fits it' $menu.Found
    Verdict ((Get-Line $menu 'Select All').Keys -eq 'Ctrl+A') 'with its keys beside a line' "$((Get-Line $menu 'Select All').Keys)"
    Shoot 'menu-page'
    Type-Keys '{ESC}'
    $gone = Read-Under $id 'For the page' 1
    Verdict (-not $gone.There) 'Escape closes it' $gone.Found
  }
  Step 'the menu of marked words' {
    Push $id 600 40
    Type-Keys '^a'
    Push $id 120 248 -Right
    $menu = Read-Under $id 'For the marked words'
    Verdict (Test-Lines $menu 'Copy', 'Highlight', 'Underline', 'Strike Out', "Find$dots") 'at marked words it offers what one does with words' $menu.Found
    $first = (Get-Line $menu 'Copy').Element.Current.BoundingRectangle
    $last = (Get-Line $menu 'Strike Out').Element.Current.BoundingRectangle
    Verdict ($first.Top -eq $last.Top -and $first.Width -lt 90) 'the first of them a row of small pictures' "Copy at $first, Strike Out at $last"
    $foot = (Get-Spot $id 120 240).Y
    Verdict ($menu.Room.Top -ge $foot) 'it stands beneath the words it is about' "the menu from $($menu.Room.Top), the words to $foot"
    $idle = @($menu.Lines | Where-Object Name -like '*app bar*')
    Verdict ($idle.Count -eq 0) 'and has no button that does nothing' (($idle | ForEach-Object Name) -join ', ')
    Shoot 'menu-words'
    Type-Keys '{ESC}'
    Push $id 120 248 -Right
    $menu = Read-Under $id 'For the marked words'
    Verdict $menu.There 'and the words are still marked after it' $menu.Found
    Press (Get-Line $menu "Find$dots")
    $words = Wait-For $id { $_.Name -eq 'Find in document' -and $_.Kind -eq 'Edit' }
    $typed = (Get-Pattern $words $value).Current.Value
    Verdict ($typed -eq 'harbour lights over the water') 'Find in it opens the find bar with the marked words' "'$typed'"
    Shoot 'menu-words-find'
    $words.Element.SetFocus()
    Type-Keys '{ESC}'
  }
  Step 'the menu of a comment' {
    Push $id 600 40
    Push $id 370 175 -Right
    $menu = Read-Under $id 'For this comment'
    Verdict (Test-Lines $menu 'Delete') 'a comment has its own menu' $menu.Found
    Shoot 'menu-comment'
    Type-Keys '{ESC}'
  }
  Step 'the menu of a field that is typed into' {
    $field = Wait-For $id { $_.Name -eq 'name' -and $_.Kind -eq 'Edit' }
    (Get-Pattern $field $value).SetValue('ab')
    Push $id 160 95
    Push $id 160 95 -Right
    $spot = Get-Spot $id 160 95
    # Windows' own menu, which has no name of ours: what lies at the pointer and to the right of it.
    $near = @(Read-Elements $id | Where-Object { $_.Kind -in 'MenuItem', 'Button' -and $_.Name } | Where-Object {
        $at = $_.Element.Current.BoundingRectangle
        -not $at.IsEmpty -and $at.Left -ge $spot.X - 80 -and $at.Left -le $spot.X + 400 -and [Math]::Abs($at.Top - $spot.Y) -le 400 -and $at.Top -gt 200 } | ForEach-Object Name)
    Verdict ('Fit Fields' -in $near) "a field keeps Windows' own menu and has our line in it" ($near -join ', ')
    Shoot 'menu-field'
    Type-Keys '{ESC}'
  }
  Step 'the menu by its keys' {
    Push $id 600 40
    Type-Keys '+{F10}'
    $menu = Read-Under $id 'For the page'
    Verdict $menu.There 'Shift+F10 opens the menu of the page' $menu.Found
    Type-Keys '{ESC}'
    [Quorra.Hand]::MenuKey()
    $menu = Read-Under $id 'For the page'
    Verdict $menu.There 'and so does the menu key' $menu.Found
    Shoot 'menu-key'
    Type-Keys '{ESC}{TAB}'
    [Quorra.Hand]::MenuKey()
    $menu = Read-Under $id 'For this link'
    Verdict $menu.There 'at the link the keyboard is on it is the link''s' "$($menu.Found); the keyboard is at $(Get-Focus)"
    Shoot 'menu-key-link'
    Type-Keys '{ESC}'
    (Wait-For $id { $_.Name -eq 'agree' -and $_.Kind -eq 'CheckBox' }).Element.SetFocus()
    [Quorra.Hand]::MenuKey()
    $menu = Read-Under $id 'For this field'
    Verdict (Test-Lines $menu 'Fit Fields') 'and in a box to tick it is the field''s' $menu.Found
    Type-Keys '{ESC}'
  }
  Step 'the menu of a finger' {
    Push $id 600 40
    Type-Keys '^a'
    $spot = Get-Spot $id 120 248
    $refused = [Quorra.Hand]::Rest($spot.X, $spot.Y, 1500)
    if ($refused -ne 0) { Write-Host "this desktop takes no finger: Windows' error $refused" }
    else {
      $menu = Read-Under $id 'For the marked words'
      Verdict $menu.There 'a finger that rests on marked words opens their menu, and they stay marked' $menu.Found
      Shoot 'menu-finger'
      Type-Keys '{ESC}'
    }
  }
  Step 'the menu at the edge' {
    $room = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    Set-Size $id $room.Width $room.Height
    [Quorra.Hand]::Click($room.Right - 40, $room.Bottom - 80, $true)
    $menu = Read-Under $id 'For the page'
    Verdict ($menu.There -and $menu.Room.Right -le $room.Right -and $menu.Room.Bottom -le $room.Bottom) `
      'at the edge of the screen the menu stands inside it' "the menu at $($menu.Room), the screen to $($room.Right), $($room.Bottom); $($menu.Found)"
    Shoot 'menu-edge'
    Type-Keys '{ESC}'
    Set-Size $id $wide 760
  }
  # Last of the menus, since it leaves the page.
  Step 'the menu of a link' {
    Push $id 600 40
    Push $id 160 175 -Right
    $menu = Read-Under $id 'For this link'
    Verdict (Test-Lines $menu 'Follow the Link', 'Delete') 'a link has its own menu' $menu.Found
    Shoot 'menu-link'
    Press (Get-Line $menu 'Follow the Link')
    Start-Sleep -Seconds 1
    $page = Read-Page $id
    Verdict ($page.Words -eq '2') 'and Follow the Link goes where it leads' "page '$($page.Words)'"
  }
  Step 'the field of the size' {
    $size = { Wait-For $id { $_.Name -eq 'Size' -and $_.Kind -eq 'Edit' } }
    $read = { (Get-Pattern (& $size) $value).Current.Value }
    $was = & $read
    $field = & $size
    $field.Element.SetFocus()
    (Get-Pattern $field $value).SetValue('15')
    Start-Sleep -Milliseconds 300
    Press (Wait-For $id { $_.Name -eq 'Small in One Row' -and $_.Kind -eq 'Button' })
    $null = Wait-For $id { $_.Name -eq 'File' -and $_.Kind -eq 'MenuItem' }
    Start-Sleep -Seconds 1
    $after = & $read
    $at = Get-Focus
    Verdict ($after -eq '15') 'a size half typed is still there after the change of the tools' "'$was', then '15', then '$after'"
    Verdict ($at -eq "Edit 'Size'") 'and the keyboard is in it' $at
    Read-Menu (Wait-For $id { $_.Name -eq 'File' -and $_.Kind -eq 'MenuItem' }) { Start-Sleep -Milliseconds 500 }
    Start-Sleep -Milliseconds 500
    $after = & $read
    Verdict ($after -eq '15') 'a menu opened and closed leaves it' "'$after'"
    (& $size).Element.SetFocus()
    Type-Keys '{ESC}'
    $after = & $read
    Verdict ($after -eq $was) 'Escape gives it up' "'$after'"
    (& $size).Element.SetFocus()
    (Get-Pattern (& $size) $value).SetValue('50')
    Type-Keys '{ENTER}'
    $after = & $read
    Verdict ($after -like '50*%*') 'and Enter shows the page at the size typed' "'$after'"
    (Get-Pattern (Wait-For $id { $_.Name -eq 'Sizes' -and $_.Kind -in 'Button', 'SplitButton' }) $expand).Expand()
    # The list opens a moment after it is asked to. A line of it is whatever kind WinUI gives a line of which
    # one is chosen, so it is known by its name; the size's own field shows 50%.
    $null = Wait-For $id { $_.Name -eq '125%' -and $_.Kind -ne 'Edit' }
    $list = @(Read-Elements $id | Where-Object { $_.Name -match '^\d+%$' -and $_.Kind -ne 'Edit' })
    Verdict (@($list | ForEach-Object Name | Sort-Object -Unique).Count -gt 3) 'the button beside it lists the sizes' `
      (($list | ForEach-Object { "$($_.Kind) $($_.Name)" }) -join ', ')
    Shoot 'sizes'
    Type-Keys '{ESC}'
  }
} finally {
  if (-not $under.HasExited) { Stop-Process -Id $id -Force }
  else { Verdict $false 'the window with the menus is still there at the end' "it exited with $($under.ExitCode)" }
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

# The looks a person can choose in Windows: photographs of the ribbon, its letters, the list, two menus
# under the pointer and the row in each, and one line, since a look is judged by looking.
function Show-Look([string]$look) {
  $window = Start-Window "`"$things`""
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
    Step "the menus in $look" {
      Push $id 600 40
      Push $id 600 40 -Right
      Shoot "$look-menu-page"
      Type-Keys '{ESC}'
      Type-Keys '^a'
      Push $id 120 248 -Right
      # One line of words beneath a picture, or none, is lower than two lines of large ones.
      $high = @((Read-Under $id 'For the marked words').Lines | Where-Object Name -in 'Copy', 'Highlight', 'Underline' |
          ForEach-Object { $_.Element.Current.BoundingRectangle.Height })
      Verdict ($high.Count -eq 3 -and -not ($high | Where-Object { $_ -gt 60 })) `
        "no word beneath a small picture is broken in $look" "the buttons are $($high -join ', ') high"
      Shoot "$look-menu-words"
      Type-Keys '{ESC}'
    }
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
