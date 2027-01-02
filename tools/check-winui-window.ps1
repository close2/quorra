# The published WinUI window's menus, tools in both forms, list of commands and find bar, read and
# pressed the way a screen reader reads and presses them: through UI Automation, with no pointer (ADRs
# 11172, 11173, 11204, 11205). Keys are typed only where a key is what is asked about: the letters of Alt,
# Alt+Q and Enter in the list. The menu under the pointer (ADR 11232) is asked for with the pointer, with
# its keys and with a finger, on a small document this script writes. So are the line above the page (ADR
# 11272), the turned view (11273) and the side panel (11274), and the bar of a task (11323). Saving, What I
# Changed and what was not saved (ADRs 11320 to 11322) are asked about on a document of their own, one window of
# which is ended by its number with a change in it. A file somebody signed has the clean copy, the earlier
# states and the menu over a signature asked of it, and one certified the question before a change (ADRs 11330,
# 11332, 11388 and 11520). Settings and What This Document May Do (ADRs
# 11346 and 11419) are asked about in every look, and once in two windows together. Every window but those the settings are about is
# started as delivered, so that none depends on what an earlier one kept; the settings file of this account and
# its lists of unsaved changes are put aside for those and put back (ADR 11275). The last files (ADRs 11442 to
# 11444) are asked about in every look, in windows whose place for settings and lists is a folder of the check's own. So
# is taking a word out of a document (ADR 11495), and the new file is opened and searched for it. What an
# organisation fixes (ADR 11537) is asked about with values of its own in the registry, which needs an administrator.
# A smaller copy (ADR 11591) is asked for in every look, and once saved, stopped and closed over. So are the
# three steps of an archive with a page before and after (ADRs 11725 and 11726), and the
# tiles of a window without a document (ADR 11685), and once an errand is done from each of its beginnings. Pages
# are chosen in their list (ADR 11755), a field for a file is given one (ADR 11756), and two pages are printed to a
# printer of the check's own that writes them to a file (ADR 11757), which needs an administrator.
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

# Some lines that belong together. What stops them short is one line WRONG, and those after them go on, with
# what these had open put away, so that one fault is one line.
function Step([string]$about, [scriptblock]$lines) {
  try { & $lines }
  catch {
    Verdict $false $about "stopped at line $($_.InvocationInfo.ScriptLineNumber): $($_.Exception.Message)"
    try {
      Type-Keys '{ESC}'
      $left = Read-Elements $id | Where-Object { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq 'CloseButton' }
      if ($left) { Press ($left | Select-Object -First 1); Start-Sleep -Milliseconds 700 }
    } catch { Write-Host "what it had open stays open: $($_.Exception.Message)" }
  }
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

# A caller that calls something of its own `$window` hides the program's place from this: PowerShell looks a name up
# where the call stands, and does not tell `$window` from `$Window`.
# With `$At` the window keeps what it keeps in that folder, in place of this account's own.
function Start-Window([string[]]$words, [switch]$Kept, [string]$At) {
  $own = $env:LOCALAPPDATA
  if (-not ($Kept -or $At)) { $words = @('--as-delivered') + $words }
  $given = @{ FilePath = (Resolve-Path $Window).Path; PassThru = $true }
  if ($words) { $given.ArgumentList = $words }
  if ($At) { $env:LOCALAPPDATA = $At }
  try { $started = Start-Process @given } finally { $env:LOCALAPPDATA = $own }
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

# The window before every other, as one that a person has just opened: a photograph is of the whole desktop.
function Come-Forward([int]$process) {
  (Get-Window $process).Element.SetFocus()
  Start-Sleep -Milliseconds 300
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
[DllImport("user32.dll")] static extern int GetSystemMetrics(int which);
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
public static void Drag(int x, int y, int toX, int toY) {
  SetCursorPos(x, y);
  System.Threading.Thread.Sleep(150);
  mouse_event(0x2u, 0, 0, 0, UIntPtr.Zero);
  // The hand's own movements: a cursor that is only put somewhere is not heard of by the window as moved.
  int wide = GetSystemMetrics(78), high = GetSystemMetrics(79);
  for (int step = 1; step <= 8; step++) {
    int atX = x + (toX - x) * step / 8, atY = y + (toY - y) * step / 8;
    mouse_event(0xC001u, (atX * 65536 + 32768) / wide, (atY * 65536 + 32768) / high, 0, UIntPtr.Zero);
    System.Threading.Thread.Sleep(40);
  }
  mouse_event(0x4u, 0, 0, 0, UIntPtr.Zero);
}
// The pointer goes down where it is put, or is let go there.
public static void Hold(int x, int y, bool down) {
  SetCursorPos(x, y);
  System.Threading.Thread.Sleep(150);
  mouse_event(down ? 0x2u : 0x4u, 0, 0, 0, UIntPtr.Zero);
}
public static void MenuKey() {
  keybd_event(0x5D, 0, 1, UIntPtr.Zero);
  keybd_event(0x5D, 0, 3, UIntPtr.Zero);
}
public static void Key(byte key, bool down) { keybd_event(key, 0, down ? 0u : 2u, UIntPtr.Zero); }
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
# have none, so that marking every word marks the line alone. A `$Plain` one has no form, of which the line
# above the page would speak first.
function New-Document([string]$path, [string]$catalog = '', [string[]]$more = @(), [switch]$Plain) {
  $words = 'BT /F0 24 Tf 60 240 Td (harbour lights over the water) Tj ET'
  $tick = '<< /Type /XObject /Subtype /Form /BBox [0 0 25 25] /Length 0 >>' + "`nstream`n`nendstream"
  $objects = @(
    '<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [9 0 R 10 0 R] /DA (/F0 12 Tf 0 g) /DR << /Font << /F0 6 0 R >> >> >>'
    '<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>'
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Contents 5 0 R /Resources << /Font << /F0 6 0 R >> >> /Annots [7 0 R 8 0 R 9 0 R 10 0 R] >>'
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Resources << >> >>'
    "<< /Length $($words.Length) >>`nstream`n$words`nendstream"
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>'
    '<< /Type /Annot /Subtype /Link /Rect [60 160 260 190] /C [0 0 1] /Dest [4 0 R /Fit] >>'
    '<< /Type /Annot /Subtype /Square /Rect [320 160 420 190] /C [1 0 0] /IC [1 0.8 0.8] /F 4 >>'
    '<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /Rect [60 80 260 110] /P 3 0 R >>'
    '<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /F 4 /Rect [320 80 345 105] /P 3 0 R /AS /Off /AP << /N << /Yes 11 0 R /Off 11 0 R >> >> >>'
    $tick) + $more
  if ($Plain) {
    $objects[0] = '<< /Type /Catalog /Pages 2 0 R'
    $objects[2] = $objects[2].Replace(' 9 0 R 10 0 R]', ']')
  }
  $objects[0] += " $catalog >>"
  Write-Objects $path $objects
}
function Write-Objects([string]$path, [string[]]$objects, [string]$trailer = '') {
  $file = "%PDF-1.7`n"
  $table = "xref`n0 $($objects.Count + 1)`n0000000000 65535 f `n"
  for ($at = 0; $at -lt $objects.Count; $at++) {
    $table += '{0:d10} 00000 n ' -f $file.Length + "`n"
    $file += "$($at + 1) 0 obj`n$($objects[$at])`nendobj`n"
  }
  $file += "${table}trailer`n<< /Size $($objects.Count + 1) /Root 1 0 R $trailer >>`nstartxref`n$($file.Length)`n%%EOF`n"
  [IO.File]::WriteAllText($path, $file, [Text.Encoding]::ASCII)
}
# One empty page behind a password: the 40-bit key of ISO 32000-2 Algorithms 2 to 4 and the plain cipher that
# goes with it, since a page without words has nothing else to encipher.
function New-LockedDocument([string]$path, [string]$password) {
  function Get-Cipher([byte[]]$key, [byte[]]$of) {
    $box = 0..255
    for ($at = $to = 0; $at -lt 256; $at++) {
      $to = ($to + $box[$at] + $key[$at % $key.Length]) % 256
      $box[$at], $box[$to] = $box[$to], $box[$at]
    }
    $i = $j = 0
    foreach ($byte in $of) {
      $i = ($i + 1) % 256
      $j = ($j + $box[$i]) % 256
      $box[$i], $box[$j] = $box[$j], $box[$i]
      [byte]($byte -bxor $box[($box[$i] + $box[$j]) % 256])
    }
  }
  $md5 = [Security.Cryptography.MD5]::Create()
  [byte[]]$pad = 0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A
  [byte[]]$word = ([Text.Encoding]::ASCII.GetBytes($password) + $pad)[0..31]
  [byte[]]$owner = Get-Cipher $md5.ComputeHash($word)[0..4] $word
  [byte[]]$id = 1..16
  [byte[]]$key = $md5.ComputeHash([byte[]]($word + $owner + [byte[]](0xFC, 0xFF, 0xFF, 0xFF) + $id))[0..4]
  [byte[]]$user = Get-Cipher $key $pad
  $hex = { param([byte[]]$bytes) '<' + [BitConverter]::ToString($bytes).Replace('-', '') + '>' }
  Write-Objects $path @(
    '<< /Type /Catalog /Pages 2 0 R >>'
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>'
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Resources << >> >>'
    "<< /Filter /Standard /V 1 /R 2 /P -4 /O $(& $hex $owner) /U $(& $hex $user) >>"
  ) "/Encrypt 4 0 R /ID [$(& $hex $id) $(& $hex $id)]"
}
$things = Join-Path ([IO.Path]::GetTempPath()) 'quorra-under-the-pointer.pdf'
New-Document $things
# The same with a file attached: two things to say, and lists in the side panel that are empty and one that is not.
$telling = Join-Path ([IO.Path]::GetTempPath()) 'quorra-two-things-to-say.pdf'
New-Document $telling '/Names << /EmbeddedFiles << /Names [(tide.txt) 12 0 R] >> >>' @(
  '<< /Type /Filespec /F (tide.txt) /UF (tide.txt) /EF << /F 13 0 R >> >>'
  "<< /Type /EmbeddedFile /Length 4 >>`nstream`nhigh`nendstream")

# Pages with notes on them, by Ada and by Ben in turn, each with a word of its own.
function New-Commented([string]$path, [int]$pages, [int]$each) {
  $objects = [Collections.Generic.List[string]]::new()
  $objects.Add('<< /Type /Catalog /Pages 2 0 R >>')
  $objects.Add("<< /Type /Pages /Count $pages /Kids [$((0..($pages - 1) | ForEach-Object { "$(3 + $_ * ($each + 1)) 0 R" }) -join ' ')] >>")
  $word = 0
  for ($page = 0; $page -lt $pages; $page++) {
    $own = 3 + $page * ($each + 1)
    $objects.Add("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Resources << >> /Annots [$((1..$each | ForEach-Object { "$($own + $_) 0 R" }) -join ' ')] >>")
    for ($note = 0; $note -lt $each; $note++) {
      $word++
      $who = if ($word % 2) { 'Ada' } else { 'Ben' }
      $left = 40 + 60 * ($note % 10)
      $foot = 250 - 40 * [Math]::Floor($note / 10)
      $objects.Add("<< /Type /Annot /Subtype /Text /Rect [$left $foot $($left + 20) $($foot + 20)] /C [1 0.8 0] /F 4 /T ($who) /Contents (word $word) >>")
    }
  }
  $file = [Text.StringBuilder]::new("%PDF-1.7`n")
  $table = [Text.StringBuilder]::new("xref`n0 $($objects.Count + 1)`n0000000000 65535 f `n")
  for ($at = 0; $at -lt $objects.Count; $at++) {
    $null = $table.Append('{0:d10} 00000 n ' -f $file.Length).Append("`n")
    $null = $file.Append("$($at + 1) 0 obj`n").Append($objects[$at]).Append("`nendobj`n")
  }
  $start = $file.Length
  $null = $file.Append($table).Append("trailer`n<< /Size $($objects.Count + 1) /Root 1 0 R >>`nstartxref`n$start`n%%EOF`n")
  [IO.File]::WriteAllText($path, $file.ToString(), [Text.Encoding]::ASCII)
}
$commented = Join-Path ([IO.Path]::GetTempPath()) 'quorra-comments.pdf'
New-Commented $commented 3 2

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

# A window on a document without a form, once its tools and its page are there; and a press on an empty place of
# that page, a page of 700 by 300 points being nearly as wide as the room it has.
function Wait-Paper([int]$process) {
  $tools = Wait-For $process { $_.Kind -eq 'TabItem' -or $_.Name -like 'Tools: *' } 60
  $title = Get-Title $process '* page *'
  if ($null -eq $tools -or $title -notlike '* page *') { throw "the window shows no page: '$title'" }
}
function Push-Paper([int]$process) {
  $own = (Get-Window $process).Element.Current.BoundingRectangle
  [Quorra.Hand]::Click([int]($own.Left + $own.Width * 0.85), [int]($own.Top + $own.Height * 0.7), $false)
  Start-Sleep -Milliseconds 600
}

# Keys to whatever has the keyboard in the window in front, which a press on the page has just decided.
function Type-Keys([string]$keys) {
  [System.Windows.Forms.SendKeys]::SendWait($keys)
  Start-Sleep -Milliseconds 600
}

# Words into the field for text of that page, and the keyboard back to the page, which ends the typing.
function Fill([int]$process, [string]$words) {
  $field = Wait-For $process { $_.Name -eq 'name' -and $_.Kind -eq 'Edit' } 60
  $field.Element.SetFocus()
  (Get-Pattern $field $value).SetValue($words)
  Push $process 600 40
}
# The field's words; where the caller names the words an act should leave there, the field has twelve
# seconds to come to them, since the window answers an act after the press has returned.
function Read-Field([int]$process, [string]$wanted) {
  $deadline = (Get-Date).AddSeconds(12)
  do {
    $has = (Get-Pattern (Wait-For $process { $_.Name -eq 'name' -and $_.Kind -eq 'Edit' } 60) $value).Current.Value
    if (-not $wanted -or $has -eq $wanted) { break }
    Start-Sleep -Milliseconds 500
  } while ((Get-Date) -lt $deadline)
  $has
}
# What these three look for is not called $like: Wait-For runs the block they give it, and there that name is
# Wait-For's own, the block itself.
function Get-Button([int]$process, [string]$called, [int]$seconds = 12) {
  Wait-For $process { $_.Name -like $called -and $_.Kind -eq 'Button' } $seconds
}
function Get-Text([int]$process, [string]$called, [int]$seconds = 12) {
  Wait-For $process { $_.Name -like $called -and $_.Kind -eq 'Text' } $seconds
}
# What the line above the page offers: a button of its own, or in a narrow window one in the list behind it.
function Get-Offer([int]$process, [string]$called) {
  $beside = Get-Button $process $called 3
  if ($beside) { return $beside }
  Press (Get-Button $process 'What to Do')
  Get-Button $process $called
}
# A command by its words, from the list of all of them.
function Run-Command([int]$process, [string]$words) {
  Type-Keys '%q'
  (Get-Pattern (Wait-For $process { $_.Name -eq 'Find a Command' -and $_.Kind -eq 'Edit' }) $value).SetValue($words)
  Start-Sleep -Milliseconds 500
  Type-Keys '{ENTER}'
  Start-Sleep -Milliseconds 500
}
# A row of the list What I Changed.
function Get-Change([int]$process, [string]$called, [int]$seconds = 12) {
  Wait-For $process { $_.Name -like $called -and $_.Kind -eq 'ListItem' } $seconds
}
# How much of the grey line round the small picture of a row is on the screen, left of the row's words, waited
# for: a picture is drawn once its row has been in sight for a moment.
function Measure-StepPicture($row, [int]$seconds = 20) {
  $deadline = (Get-Date).AddSeconds($seconds)
  do {
    Start-Sleep -Milliseconds 500
    $at = $row.Element.Current.BoundingRectangle
    $picture = [System.Drawing.Bitmap]::new([int]$at.Width, [int]$at.Height)
    $drawing = [System.Drawing.Graphics]::FromImage($picture)
    $drawing.CopyFromScreen([int]$at.Left, [int]$at.Top, 0, 0, $picture.Size)
    $edge = 0
    for ($x = 0; $x -lt $picture.Width; $x++) {
      for ($y = 0; $y -lt $picture.Height; $y++) {
        $one = $picture.GetPixel($x, $y)
        if ($one.R -eq 0x80 -and $one.G -eq 0x80 -and $one.B -eq 0x80) { $edge++ }
      }
    }
    $drawing.Dispose()
    $picture.Dispose()
  } while ($edge -lt 150 -and (Get-Date) -lt $deadline)
  $edge
}
# A row that is out of sight has no place, so it is brought into sight first.
function Click-On($one) {
  if ($null -eq $one) { throw 'there is no row to click on' }
  $scroll = $null
  if ($one.Element.TryGetCurrentPattern([System.Windows.Automation.ScrollItemPattern]::Pattern, [ref]$scroll)) {
    $scroll.ScrollIntoView()
    Start-Sleep -Milliseconds 500
  }
  $at = $one.Element.Current.BoundingRectangle
  if (-not ($at.Width -gt 0 -and $at.Width -lt 100000)) { throw "$($one.Kind) '$($one.Name)' has no place on the screen" }
  [Quorra.Hand]::Click([int]($at.Left + $at.Width / 2), [int]($at.Top + 12), $false)
  Start-Sleep -Milliseconds 900
}

# The system's own dialogue for a file, which is a window of another program: waited for, photographed, and
# given a whole path. What stood in its line for the name before comes back, and what stood there then.
function Give-Place([string]$path, [string]$shot) {
  # It has the keyboard in that line, whichever program it belongs to.
  $line = $null
  for ($try = 0; $try -lt 40 -and $null -eq $line; $try++) {
    Start-Sleep -Milliseconds 500
    try {
      $one = [System.Windows.Automation.AutomationElement]::FocusedElement
      if ($one.Current.ControlType.ProgrammaticName -eq 'ControlType.Edit' -and $one.Current.ClassName -eq 'Edit') { $line = $one }
    } catch { }
  }
  Shoot $shot
  if ($null -eq $line) { return @{ There = $false; Focus = Get-Focus; Proposed = ''; Typed = '' } }
  $proposed = $line.GetCurrentPattern($value::Pattern).Current.Value
  # Pasted as a person would: words the line is given by a program are not what the dialogue goes on with.
  Set-Clipboard -Value $path
  Type-Keys '^a'
  Type-Keys '^v'
  $typed = $line.GetCurrentPattern($value::Pattern).Current.Value
  $focus = Get-Focus
  Type-Keys '{ENTER}'
  @{ There = $true; Focus = $focus; Proposed = $proposed; Typed = $typed }
}

# The dialogue with this title: whether it is up, waited for, and whether it has gone.
function Wait-Dialogue([int]$process, [string]$title) {
  $close = Wait-For $process { $_.Name -eq 'Close' -and $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq 'CloseButton' }
  if ($null -eq $close) { return $false }
  $null -ne (Wait-For $process { $_.Name -eq $title -and $_.Kind -in 'Text', 'Window', 'Pane' })
}
function Close-Dialogue([int]$process) {
  $close = { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq 'CloseButton' }
  Press (Wait-For $process $close)
  for ($look = 0; $look -lt 20; $look++) {
    Start-Sleep -Milliseconds 300
    if (-not (Read-Elements $process | Where-Object $close)) { return $true }
  }
  $false
}
# The buttons of the dialogue in front whose words have not the room to stand whole, on as many lines as they
# take: the automation tree has the words of a button that is cut as those of one that is not.
function Get-CutButtons([int]$process, [string]$look, [string[]]$called = @()) {
  # WinUI lets letters grow less the larger they are: at 200 % the 14 of a button become 25, on lines of 33.
  $size, $line = if ($look -eq 'large-text') { 25, 33 } else { 14, 19 }
  $font = [System.Drawing.Font]::new('Segoe UI', $size, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
  $flags = [System.Windows.Forms.TextFormatFlags]::NoPadding
  $wide = { param($words) [System.Windows.Forms.TextRenderer]::MeasureText($words, $font, [System.Drawing.Size]::Empty, $flags).Width }
  $named = { $_.Kind -eq 'Button' -and ($_.Name -in $called -or $_.Element.Current.AutomationId -in 'PrimaryButton', 'SecondaryButton', 'CloseButton') }
  foreach ($button in Read-Elements $process | Where-Object $named) {
    $room = $button.Element.Current.BoundingRectangle
    $lines = 1
    $so_far = ''
    $too_long = $false
    foreach ($word in $button.Name -split ' ') {
      $longer = "$so_far $word".Trim()
      if ((& $wide $longer) -gt $room.Width - 20 -and $so_far) { $lines++; $longer = $word }
      $too_long = $too_long -or (& $wide $longer) -gt $room.Width - 20
      $so_far = $longer
    }
    if ($too_long -or $room.Height -lt $lines * $line + 4) {
      "'$($button.Name)' takes $lines line(s) and has $([int]$room.Width) by $([int]$room.Height)"
    }
  }
  $font.Dispose()
}
# A row's control by the row's name; a switch is a button that can be on.
function Get-Setting([int]$process, [string]$called, [int]$seconds = 12) {
  Wait-For $process { $_.Name -eq $called -and $_.Kind -in 'Edit', 'ComboBox', 'Button' } $seconds
}
# A page of the settings, whose names stand beside the rows or, in a narrow dialogue, in a list above them.
function Open-Page([int]$process, [string]$name) {
  $beside = Wait-For $process { $_.Name -eq $name -and $_.Kind -eq 'ListItem' } 2
  if ($beside) { (Get-Pattern $beside $selection).Select() }
  else {
    $above = Wait-For $process { $_.Name -eq 'Settings' -and $_.Kind -eq 'ComboBox' }
    (Get-Pattern $above $expand).Expand()
    (Get-Pattern (Wait-For $process { $_.Name -eq $name -and $_.Kind -eq 'ListItem' }) $selection).Select()
    (Get-Pattern $above $expand).Collapse()
  }
  Start-Sleep -Milliseconds 700
}
# The word chosen in a row, or, with one, that word chosen in it.
function Use-Choice([int]$process, [string]$called, [string]$wanted) {
  $row = Get-Setting $process $called
  (Get-Pattern $row $expand).Expand()
  $item = Wait-For $process { $_.Kind -eq 'ListItem' -and $(if ($wanted) { $_.Name -like $wanted } else { Test-Chosen $_ }) -and
    [Math]::Abs($_.Element.Current.BoundingRectangle.Left - $row.Element.Current.BoundingRectangle.Left) -lt 40 }
  if ($wanted) { (Get-Pattern $item $selection).Select() }
  (Get-Pattern $row $expand).Collapse()
  Start-Sleep -Milliseconds 700
  $item.Name
}

# The settings and what the document in front may do (ADRs 11346 and 11419): by the keyboard alone, by the
# names and sentences of their rows, and with what is not taken said beneath its row.
function Show-Settings([int]$id, [string]$look) {
  Step "the settings by the keyboard in $look" {
    Push $id 600 40
    Type-Keys '^,'
    Verdict (Wait-Dialogue $id 'Settings') 'Ctrl+, shows the settings' "the keyboard at $(Get-Focus)"
    $focus = Get-Focus
    Verdict ($focus -in "ListItem 'Opening and View'", "ComboBox 'Settings'") 'with the keyboard on the names of the pages' $focus
    Shoot "$look-settings"
    Type-Keys '{DOWN}{TAB}'
    $focus = Get-Focus
    Verdict ($focus -eq "Edit 'Name on your comments'") 'Down goes to the next page and Tab into its first row' $focus
    Type-Keys 'Ada{ENTER}'
    Open-Page $id 'Opening and View'
    Open-Page $id 'Comments and Forms'
    $name = Get-Setting $id 'Name on your comments'
    $has = (Get-Pattern $name $value).Current.Value
    Verdict ($has -eq 'Ada' -and $name.Help -like 'Stands over every comment*') 'what is typed there holds, and the row says what it is for' "'$has': $($name.Help)"
    Shoot "$look-settings-comments"
  }
  Step "a setting that is not taken in $look" {
    Open-Page $id 'Saving, Language, Memory'
    $memory = Get-Setting $id 'Memory for pictures'
    $was = (Get-Pattern $memory $value).Current.Value
    $memory.Element.SetFocus()
    (Get-Pattern $memory $value).SetValue('many')
    Type-Keys '{ENTER}'
    $why = Get-Text $id 'Write a whole number*'
    $help = (Get-Setting $id 'Memory for pictures').Help
    Verdict ($null -ne $why -and $help -like 'Write a whole number*') 'a word where a number belongs is refused, and why stands beneath the row' "'$($why.Name)'; the row says '$help'"
    Shoot "$look-settings-refused"
    Type-Keys '{ESC}'
    $has = (Get-Pattern (Get-Setting $id 'Memory for pictures') $value).Current.Value
    $why = Get-Text $id 'Write a whole number*' 1
    Verdict ($has -eq $was -and $null -eq $why -and (Wait-Dialogue $id 'Settings')) 'Escape gives the word up and leaves the dialogue there' "'$has'"
  }
  Step "a page as delivered in $look" {
    Open-Page $id 'Opening and View'
    $toggle = [System.Windows.Automation.TogglePattern]
    $on = { (Get-Pattern (Get-Setting $id 'Show words that have no typeface') $toggle).Current.ToggleState }
    $was = & $on
    (Get-Pattern (Get-Setting $id 'Show words that have no typeface') $toggle).Toggle()
    Start-Sleep -Milliseconds 700
    $then = & $on
    Press (Get-Button $id 'As Delivered')
    Start-Sleep -Milliseconds 700
    $back = & $on
    Verdict ($was -ne $then -and $back -eq $was) 'a switch is changed, and As Delivered puts the page back' "$was, $then, $back"
    $gone = Close-Dialogue $id
    $focus = Get-Focus
    Verdict ($gone -and $focus -notlike 'Button*') 'Close closes it and gives the page the keyboard' "the keyboard at $focus"
  }
  Step "what this document may do in $look" {
    Push $id 600 40
    Type-Keys 'r'
    $rows = Wait-Dialogue $id 'What This Document May Do'
    $printing = Get-Setting $id 'Printing'
    Verdict ($rows -and $printing.Kind -eq 'ComboBox' -and $printing.Help) 'R shows what this document may do, a row for each thing' "$($printing.Kind) '$($printing.Name)': $($printing.Help)"
    $first = Use-Choice $id 'Printing' ''
    Shoot "$look-may-do"
    $null = Use-Choice $id 'Printing' 'Ask Me'
    $then = Use-Choice $id 'Printing' ''
    Verdict ($first -like '*(*)' -and $then -eq 'Ask Me') 'a row begins with what the settings say, and holds what is chosen' "'$first', then '$then'"
    Press (Get-Button $id 'All As in Settings')
    Start-Sleep -Milliseconds 700
    $back = Use-Choice $id 'Printing' ''
    Verdict ($back -eq $first) 'All As in Settings takes it back' "'$back'"
    Press (Get-Button $id "For Every Document$dots")
    $there = (Wait-Dialogue $id 'Settings') -and $null -ne (Get-Setting $id 'Running its scripts')
    Verdict $there 'and its button leads to the same rows for every document' "there: $there"
    Shoot "$look-settings-may-do"
    $null = Close-Dialogue $id
  }
}

# Something that lies over the page, by the name this program gave it; nothing where it has gone.
function Get-Over([int]$process, [string]$which, [int]$seconds = 6) {
  Wait-For $process { try { $_.Element.Current.AutomationId -eq $which } catch { $false } } $seconds
}
function Test-Gone([int]$process, [string]$which) {
  for ($look = 0; $look -lt 10; $look++) {
    if ($null -eq (Get-Over $process $which 0)) { return $true }
    Start-Sleep -Milliseconds 300
  }
  $false
}

# The bar at marked words and the box of a note (ADR 11421): with the mouse and with the keyboard alone.
function Show-Notes([int]$id, [string]$look) {
  Step "the bar at marked words in $look" {
    Push $id 600 40
    Type-Keys '^a'
    $bar = Get-Over $id 'MarkedBar'
    $menu = Read-Under $id 'For the marked words'
    Verdict ($bar.Kind -eq 'ToolBar' -and (Test-Lines $menu 'Highlight', 'Underline', 'Strike Out', 'Note', 'Copy')) `
      'a small bar with its commands comes beside words that were marked' $menu.Found
    $dumb = @($menu.Lines | Where-Object { -not $_.Element.Current.HelpText })
    Verdict ($dumb.Count -eq 0) 'each of which says what it will do' (($dumb | ForEach-Object Name) -join ', ')
    $words = @{ Top = (Get-Spot $id 60 262).Y; Foot = (Get-Spot $id 60 236).Y }
    Verdict ($menu.Room.Bottom -le $words.Top -or $menu.Room.Top -ge $words.Foot) 'it covers none of the words' `
      "the bar from $($menu.Room.Top) to $($menu.Room.Bottom), the words from $($words.Top) to $($words.Foot)"
    Shoot "$look-marked-bar"
    Type-Keys '{TAB}'
    $focus = Get-Focus
    Verdict ($focus -eq "Button 'Highlight'") 'Tab goes into it' "the keyboard at $focus"
    Type-Keys '{ESC}'
    Verdict (Test-Gone $id 'MarkedBar') 'and Escape takes it away' "the keyboard at $(Get-Focus)"
  }
  Step "a note beside marked words in $look" {
    Push $id 600 40
    Type-Keys '^a'
    Type-Keys 'n'
    $box = Get-Over $id 'NoteBox'
    Start-Sleep -Milliseconds 500
    $focus = Get-Focus
    Verdict ($box.Name -eq 'New note' -and $focus -eq "Edit 'Note'") 'N puts up the box of a new note with the keyboard in it' "'$($box.Name)', the keyboard at $focus"
    Type-Keys 'ask Ada'
    $has = (Get-Pattern (Get-Over $id 'NoteField') $value).Current.Value
    Verdict ($has -eq 'ask Ada') 'which holds what is typed and no more' "'$has'"
    Shoot "$look-new-note"
    Type-Keys '^{ENTER}'
    Verdict (Test-Gone $id 'NoteBox') 'Ctrl+Enter keeps it and the box goes' "the keyboard at $(Get-Focus)"
  }
  Step "the box of a note in $look" {
    Push $id 600 40
    Push $id 12 252
    $box = Get-Over $id 'NoteBox'
    $words = Get-Text $id 'ask Ada'
    Verdict ($box.Name -like 'Comment by *' -and $null -ne $words) 'a click on a note opens its box with the words of the note' "'$($box.Name)': '$($words.Name)'"
    Shoot "$look-note-read"
    Type-Keys '{ESC}'
    $null = Test-Gone $id 'NoteBox'
  }
  Step "the box of a comment in $look" {
    Push $id 600 40
    Push $id 370 175
    $box = Get-Over $id 'NoteBox'
    Start-Sleep -Milliseconds 500
    $focus = Get-Focus
    Verdict ($box.Kind -eq 'Group' -and $box.Name -like 'Comment*' -and $focus -eq "Button 'Reply'") `
      'a click on a comment opens its box, with the keyboard on its first button' "$($box.Kind) '$($box.Name)', the keyboard at $focus"
    $inside = $box.Element.Current.BoundingRectangle
    $edge = (Get-Window $id).Element.Current.BoundingRectangle
    Verdict ($inside.Left -ge $edge.Left -and $inside.Right -le $edge.Right -and $inside.Bottom -le $edge.Bottom) `
      'the box stands inside the window' "the box $inside, the window $edge"
    Shoot "$look-note-box"
    Type-Keys '{ENTER}'
    Start-Sleep -Milliseconds 500
    if ((Get-Focus) -like "Edit 'Your name*") { Type-Keys 'Ada{ENTER}'; Start-Sleep -Milliseconds 500 }
    $focus = Get-Focus
    Verdict ($focus -eq "Edit 'Your answer'") 'Reply asks for the answer, after a name where there is none yet' "the keyboard at $focus"
    Type-Keys 'the tide is in'
    Shoot "$look-note-answer"
    Type-Keys '^{ENTER}'
    $said = Get-Text $id 'the tide is in'
    Verdict ($null -ne $said) 'and the answer stands in the box' "'$($said.Name)'"
    $toggle = [System.Windows.Automation.TogglePattern]
    $done = { $_.Name -eq 'Done' -and $_.Kind -eq 'CheckBox' }
    (Get-Pattern (Wait-For $id $done) $toggle).Toggle()
    Start-Sleep -Milliseconds 900
    $state = (Get-Pattern (Wait-For $id $done) $toggle).Current.ToggleState
    Verdict ("$state" -eq 'On') 'Done marks the comment as dealt with' "$state"
    Shoot "$look-note-done"
    Type-Keys '{ESC}'
    Verdict (Test-Gone $id 'NoteBox') 'and Escape closes the box' "the keyboard at $(Get-Focus)"
  }
}

# The list of every comment (ADR 11422): by the keyboard alone, its search, several rows at once, the page
# that goes along and what stands pale on it.
function Get-Rows([int]$process) { @(Read-Elements $process | Where-Object { $_.Kind -eq 'ListItem' -and $_.Name -match 'word \d+|^Page \d' }) }
function Get-Marked([int]$process) { @(Get-Rows $process | Where-Object { Test-Chosen $_ }) }
function Wait-Status([int]$process, [string]$wanted, [int]$seconds = 12) {
  Wait-For $process { try { $_.Element.Current.AutomationId -eq 'CommentStatus' -and $_.Name -eq $wanted } catch { $false } } $seconds
}
function Show-Comments([string]$look) {
  $papers = Start-Window "`"$commented`""
  $id = $papers.Id
  try {
    Step "the list of comments in $look" {
      $null = Wait-For $id { $_.Kind -eq 'TabItem' -or $_.Name -like 'Tools: *' } 60
      Set-Size $id $wide 760
      Run-Command $id 'all comments'
      $all = Wait-Status $id '6 comments'
      $focus = Get-Focus
      Verdict ($null -ne $all -and $focus -eq "Edit 'Search comments'") 'Comments lists them all with the keyboard in its search' "'$($all.Name)', the keyboard at $focus"
      $rows = Get-Rows $id
      $first = $rows | Where-Object Name -like '*word 1*' | Select-Object -First 1
      Verdict ($rows[0].Name -like 'Page 1*' -and $first.Name -like '*Ada*word 1') 'a page has its name over its comments, and a row says whose it is and what it says' (($rows | ForEach-Object Name) -join ' | ')
      Shoot "$look-comments"
    }
    Step "the comments by the keyboard in $look" {
      Type-Keys '{DOWN}'
      $focus = Get-Focus
      Verdict ($focus -like "ListItem '*word 1'") 'Down goes from the search to the first comment' "the keyboard at $focus"
      Type-Keys '{DOWN}'
      Type-Keys '{DOWN}'
      $focus = Get-Focus
      $page = (Read-Page $id).Words
      Verdict ($focus -like "ListItem '*word 3'" -and $page -eq '2') 'the arrows pass over the name of a page, and the page goes along' "the keyboard at $focus, page '$page'"
      Type-Keys '+{DOWN}'
      $chosen = Get-Marked $id
      $accept = Get-Button $id 'Accept'
      $dumb = @('Accept', 'Reject', 'Delete', 'Yellow', 'Green', 'Blue', 'Red' | Where-Object { -not (Get-Button $id $_ 2).Help })
      Verdict ($chosen.Count -eq 2 -and $null -ne $accept -and $dumb.Count -eq 0) 'Shift and an arrow chooses two, for which there are more buttons, each with a sentence' "$($chosen.Count) chosen; without one: $($dumb -join ', ')"
      $room = (Get-Over $id 'CommentRows').Element.Current.BoundingRectangle
      $foot = (Get-Window $id).Element.Current.BoundingRectangle.Bottom
      Verdict ($room.Height -ge 150 -and $room.Bottom -le $foot) 'the buttons leave the rows their room' "the rows $room, the window down to $foot"
      Shoot "$look-comments-several"
      Press $accept
      Start-Sleep -Milliseconds 900
      $focus = Get-Focus
      Verdict ($focus -like "Edit 'Your name*") 'Accept asks for a name where there is none yet' "the keyboard at $focus"
      Type-Keys 'Cleo{ENTER}'
      Type-Keys '{ESC}'
      $null = Test-Gone $id 'NoteBox'
      $one = Get-Change $id '*word 3*Accepted*Cleo*'
      $other = Get-Change $id '*word 4*Accepted*Cleo*'
      Verdict ($null -ne $one -and $null -ne $other) 'and marks them both in the whole of that name once it is given, which their rows say' "'$($one.Name)', '$($other.Name)'"
      Shoot "$look-comments-accepted"
    }
    Step "a comment ticked and opened in $look" {
      Click-On (Get-Change $id '*word 1*')
      $page = (Read-Page $id).Words
      Verdict ((Get-Marked $id).Count -eq 1 -and $page -eq '1') 'a click on a row chooses it and goes to its page' "$((Get-Marked $id).Count) chosen, page '$page'"
      Type-Keys ' '
      $done = Get-Change $id '*word 1*Done*'
      Verdict ($null -ne $done) 'Space ticks it off' "'$($done.Name)'"
      Type-Keys '{ENTER}'
      $box = Get-Over $id 'NoteBox'
      $words = Get-Text $id 'word 1'
      Verdict ($null -ne $box -and $null -ne $words) 'and Enter opens its box' "'$($box.Name)', the keyboard at $(Get-Focus)"
      Type-Keys '{ESC}'
      $null = Test-Gone $id 'NoteBox'
    }
    Step "the menu of a comment in $look" {
      $row = Get-Change $id '*word 2*'
      $at = $row.Element.Current.BoundingRectangle
      [Quorra.Hand]::Click([int]($at.Left + $at.Width / 2), [int]($at.Top + 12), $true)
      $menu = Read-Under $id 'For this comment'
      $chosen = Get-Marked $id
      Verdict ((Test-Lines $menu @('Reply', 'Done', 'Delete')) -and $chosen.Count -eq 1 -and $chosen[0].Name -like '*word 2*') `
        'the right button on a row chooses it and offers what the buttons do' "$($menu.Found); $(($chosen | ForEach-Object Name) -join ', ')"
      Shoot "$look-comments-menu"
      (Get-Pattern (Get-Line $menu 'Done') ([System.Windows.Automation.TogglePattern])).Toggle()
      $done = Get-Change $id '*word 2*Done*'
      Verdict ($null -ne $done) 'Done in it ticks that comment off' "'$($done.Name)'"
      Click-On (Get-Change $id '*word 3*')
      Type-Keys '+{DOWN}'
      [Quorra.Hand]::MenuKey()
      Start-Sleep -Milliseconds 600
      $menu = Read-Under $id 'For these comments'
      Verdict (Test-Lines $menu @('Accept', 'Reject', 'Delete')) 'the menu key asks for all that are chosen' $menu.Found
      Type-Keys '{ESC}'
    }
    Step "a comment deleted in $look" {
      Click-On (Get-Change $id '*word 6*')
      Type-Keys '{DELETE}'
      $fewer = Wait-Status $id '5 comments'
      $focus = Get-Focus
      Verdict ($null -ne $fewer -and $focus -like "ListItem '*word*'") 'Delete takes a comment off, and the keyboard stays in the list' "'$($fewer.Name)', the keyboard at $focus"
      Type-Keys '^z'
      $all = Wait-Status $id '6 comments'
      Verdict ($null -ne $all) 'and Ctrl+Z brings it back' "'$($all.Name)'"
    }
    Step "the search of the comments in $look" {
      (Get-Over $id 'CommentSearch').Element.SetFocus()
      Type-Keys 'ben'
      $some = Wait-Status $id '3 of 6 comments'
      $offer = Get-Button $id 'By Ben*'
      Verdict ($null -ne $some -and $null -ne $offer) 'the search leaves the comments it finds and offers ways to go on' "'$($some.Name)', '$($offer.Name)'"
      $pale = Get-Over $id 'CommentPale'
      (Get-Pattern $pale ([System.Windows.Automation.TogglePattern])).Toggle()
      Start-Sleep -Milliseconds 900
      Verdict ([bool]$pale.Help) 'and a switch, which says what it does, draws the others pale on the page' "$($pale.Help)"
      Shoot "$look-comments-search"
      # The ways to go on are there while somebody is at the search, which the switch was not.
      (Get-Over $id 'CommentSearch').Element.SetFocus()
      Press (Get-Button $id 'By Ben*')
      Start-Sleep -Milliseconds 700
      $typed = (Get-Pattern (Get-Over $id 'CommentSearch') $value).Current.Value
      Verdict ($typed -eq 'by:Ben ') 'a way that is taken stands in the search' "'$typed'"
      (Get-Over $id 'CommentSearch').Element.SetFocus()
      Type-Keys '{ESC}'
      $all = Wait-Status $id '6 comments'
      Verdict ($null -ne $all) 'Escape empties it, and all are back' "'$($all.Name)'"
    }
  } finally {
    if (-not $papers.HasExited) { Stop-Process -Id $id -Force }
  }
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
    $nowhere = Wait-For $id { $_.Name -eq 'Not in this document' }
    Verdict ($null -ne $nowhere) 'a word nowhere is said plainly, while it is typed' "$($nowhere.Name)"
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
    # The title bar's button to close the window has the same name, and the bar's may stand in its second line.
    $close = Get-Over $id 'FindClose'
    if ($close.Name -ne 'Close') { throw "the find bar has no button Close, but '$($close.Name)'" }
    Press $close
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
  Step 'the bar and the mouse' {
    Push $id 600 40
    $from = Get-Spot $id 62 248
    $to = Get-Spot $id 200 248
    [Quorra.Hand]::Drag($from.X, $from.Y, $to.X, $to.Y)
    $bar = Get-Over $id 'MarkedBar'
    Verdict ($null -ne $bar) 'words marked with the mouse bring the bar beside them' "$($bar.Kind) '$($bar.Name)'"
    Shoot 'marked-bar-mouse'
    $away = Get-Spot $id 600 40
    [Quorra.Hand]::Drag($away.X, $away.Y, $away.X, $away.Y)
    Verdict (Test-Gone $id 'MarkedBar') 'which goes with the pointer or a press' ''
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

# The line above the page, the turned view and the side panel, on the document with two things to say.
$telling = (Resolve-Path $telling).Path
$told = Start-Window "`"$telling`""
$id = $told.Id
try {
  $fields = 'This document has fields to fill in.'
  $files = 'A file is attached to this document.'
  $line = { param([int]$seconds = 12) Wait-For $id { $_.Name -in $fields, $files -and $_.Kind -eq 'Text' } $seconds }
  $button = { param([string]$name, [int]$seconds = 12) Wait-For $id { $_.Name -eq $name -and $_.Kind -eq 'Button' } $seconds }
  Step 'the line above the page' {
    $null = Wait-For $id { $_.Name -eq 'Read' -and $_.Kind -eq 'TabItem' } 120
    Set-Size $id $wide 760
    $first = & $line 60
    Verdict ($null -ne $first) 'a document with something to say has a line above the page' "$($first.Kind) '$($first.Name)'"
    $does = Wait-For $id { $_.Name -in 'Next Field', 'Show Them' -and $_.Kind -eq 'Button' }
    $hide = & $button 'Hide It'
    $more = & $button '1 more'
    Verdict ($null -ne $does -and $null -ne $hide -and $null -ne $more) 'with what can be done, Hide It and the other thing behind a button' `
      "'$($does.Name)', '$($hide.Name)', '$($more.Name)'"
    $inside = Test-Inside $id
    Verdict $inside.Whole 'it ends inside the window' $inside.Found
    Shoot 'line'
    Press $more
    $other = Wait-For $id { $_.Name -in $fields, $files -and $_.Name -ne $first.Name -and $_.Kind -eq 'Text' }
    Verdict ($null -ne $other) 'the button shows the other thing' "'$($other.Name)'"
    Shoot 'line-more'
    Type-Keys '{ESC}'
  }
  Step 'the line by its keys' {
    Push $id 600 40
    Type-Keys '{F6}'
    $at = Get-Focus
    Verdict ($at -in "Button 'Next Field'", "Button 'Show Them'") 'F6 goes from the page to the line' $at
    Type-Keys '+{F6}'
    $at = Get-Focus
    Verdict ($at -notlike 'Button*') 'and Shift+F6 back to the page' $at
  }
  Step 'the line in a narrow window' {
    Set-Size $id 640 760
    $null = & $line
    $inside = Test-Inside $id
    Verdict $inside.Whole 'the line ends inside a narrow window' $inside.Found
    Shoot 'line-narrow'
    $more = Wait-For $id { $_.Name -in '1 more', 'What to Do' -and $_.Kind -eq 'Button' }
    Press $more
    $does = & $button 'Next Field'
    $also = & $button 'Show Them'
    Verdict ($null -ne $does -and $null -ne $also) 'and what can be done about either thing is behind its button' "'$($more.Name)' shows '$($does.Name)' and '$($also.Name)'"
    Shoot 'line-narrow-more'
    Type-Keys '{ESC}'
    Set-Size $id $wide 760
  }
  Step 'the line put away' {
    $first = & $line
    $before = Get-Spot $id 60 110
    Press (& $button 'Hide It')
    Start-Sleep -Milliseconds 700
    $second = & $line
    Verdict ($null -ne $second -and $second.Name -ne $first.Name) 'Hide It takes the line away and the other one comes' "'$($first.Name)', then '$($second.Name)'"
    Press (& $button 'Hide It')
    Start-Sleep -Milliseconds 700
    $none = & $line 1
    $after = Get-Spot $id 60 110
    Verdict ($null -eq $none) 'and after the last there is none' "'$($none.Name)'"
    Verdict ($before.Y -eq $after.Y -and $before.X -eq $after.X) 'the page stays where it is' "the field from $($before.X), $($before.Y) to $($after.X), $($after.Y)"
    Shoot 'line-hidden'
  }
  Step 'the list of what was said' {
    (Get-Pattern (Wait-For $id { $_.Name -eq 'File' -and $_.Kind -ne 'MenuItem' }) $expand).Expand()
    Press (Wait-For $id { $_.Name -eq 'Notices' -and $_.Kind -eq 'MenuItem' })
    $head = Wait-For $id { $_.Name -eq 'Notices' -and $_.Kind -in 'Text', 'Window' }
    $both = @(Read-Elements $id | Where-Object { $_.Name -in $fields, $files -and $_.Kind -eq 'Text' } | ForEach-Object Name | Sort-Object -Unique)
    Verdict ($null -ne $head -and $both.Count -eq 2) 'Notices lists both, after they were put away' ($both -join ' ')
    Shoot 'notices'
    Type-Keys '{ESC}'
  }

  Step 'the turned view' {
    $room = { (Wait-For $id { $_.Name -eq 'name' -and $_.Kind -eq 'Edit' }).Element.Current.BoundingRectangle }
    Push $id 600 40 -Right
    Press (Get-Line (Read-Under $id 'For the page') 'Rotate View Right')
    Start-Sleep -Seconds 2
    $at = & $room
    Verdict ($at.Height -gt $at.Width) 'Rotate View Right turns the page and the field on it' "the field is $($at.Width) by $($at.Height)"
    # A quarter clockwise: up on the page is right on the screen, and right on the page is down.
    $size = $at.Height / 200
    $turned = { param([double]$x, [double]$y) @{ X = [int]($at.Left + ($y - 80) * $size); Y = [int]($at.Top + ($x - 60) * $size) } }
    $spot = & $turned 370 175
    [Quorra.Hand]::Click($spot.X, $spot.Y, $true)
    $menu = Read-Under $id 'For this comment'
    Verdict $menu.There 'the menu of a comment is where the comment is now' "$($menu.Found), asked for at $($spot.X), $($spot.Y)"
    Shoot 'turned'
    $box = (Wait-For $id { $_.Name -eq 'agree' -and $_.Kind -eq 'CheckBox' }).Element.Current.BoundingRectangle
    Verdict ([Math]::Abs($box.Width - 25 * $size) -lt 3 -and [Math]::Abs($box.Height - 25 * $size) -lt 3) `
      'the box to tick fills its own room there' "$($box.Width) by $($box.Height), of $(25 * $size)"
    Type-Keys '{ESC}'
    $spot = & $turned 600 40
    [Quorra.Hand]::Click($spot.X, $spot.Y, $true)
    Press (Get-Line (Read-Under $id 'For the page') 'Rotate View Left')
    Start-Sleep -Seconds 2
    $at = & $room
    Verdict ($at.Width -gt $at.Height) 'and Rotate View Left turns it back' "the field is $($at.Width) by $($at.Height)"
  }

  Step 'the side panel' {
    # What the turn said stands for some seconds, or goes when it is told to; the page does not move by that.
    $hide = & $button 'Hide It' 1
    if ($hide) { Press $hide }
    Push $id 600 40
    Type-Keys '{F4}'
    $choice = Wait-For $id { $_.Name -eq 'Panel' -and $_.Kind -eq 'ComboBox' }
    Start-Sleep -Seconds 1
    # Every line was put away before, and the page has another size: the room above it is the page's again.
    $over = $choice.Element.Current.BoundingRectangle.Top
    $field = (Wait-For $id { $_.Name -eq 'name' -and $_.Kind -eq 'Edit' }).Element.Current.BoundingRectangle
    $top = $field.Top - 190 * $field.Width / 200
    $row = $null -ne (& $line 1) -or $null -ne (& $button 'Hide It' 1)
    Verdict (-not $row -and $top -lt $over) 'the row of a line put away goes when the panel gives the page another size' "a line: $row; the page begins at $top, the panel's first row at $over"
    (Get-Pattern $choice $expand).Expand()
    $contents = Wait-For $id { $_.Name -eq 'Contents' -and $_.Kind -eq 'ListItem' }
    $has = Wait-For $id { $_.Name -eq 'Files' -and $_.Kind -eq 'ListItem' }
    Verdict ($contents.Help -eq 'No contents in this document.' -and -not $has.Help) 'an empty list says so among the others, and one that has something does not' `
      "Contents: '$($contents.Help)'; Files: '$($has.Help)'"
    Shoot 'panel-choice'
    (Get-Pattern $contents $selection).Select()
    (Get-Pattern $choice $expand).Collapse()
    $why = Wait-For $id { $_.Name -eq 'No contents in this document.' -and $_.Kind -eq 'Text' }
    Verdict ($null -ne $why) 'and in its own room' "'$($why.Name)'"
    Shoot 'panel-empty'
    (Get-Pattern $choice $expand).Expand()
    (Get-Pattern (Wait-For $id { $_.Name -eq 'Pages' -and $_.Kind -eq 'ListItem' }) $selection).Select()
    (Get-Pattern $choice $expand).Collapse()
    $second = Wait-For $id { $_.Name -eq 'Page 2' -and $_.Kind -eq 'ListItem' }
    $at = $second.Element.Current.BoundingRectangle
    [Quorra.Hand]::Click([int]($at.Left + 30), [int]($at.Top + 12), $false)
    Start-Sleep -Seconds 1
    $focus = Get-Focus
    $page = (Read-Page $id).Words
    Verdict ($page -eq '2' -and $focus -like 'ListItem*') 'a click on a page goes there and leaves the keyboard in the list' "page '$page', the keyboard at $focus"
    Type-Keys '{UP}{ENTER}'
    Start-Sleep -Seconds 1
    $focus = Get-Focus
    $page = (Read-Page $id).Words
    Verdict ($page -eq '1' -and $focus -notlike 'ListItem*') 'Enter goes there and gives the page the keyboard' "page '$page', the keyboard at $focus"
    Shoot 'panel-pages'
    $inner = @(Read-Elements $id | Where-Object Name -match 'quorra_[a-z]|Exception' | ForEach-Object Name)
    Verdict ($inner.Count -eq 0) 'and the window shows nobody the name of an inner function' ($inner -join ', ')
  }

  # The row and the bar of a task: the page stays where it is, whichever task is taken up.
  Step 'the bar of a task' {
    Push $id 600 40
    Type-Keys '{F4}'
    Press (Wait-For $id { $_.Name -eq 'Small in One Row' -and $_.Kind -eq 'Button' })
    $null = Wait-For $id { $_.Name -eq 'File' -and $_.Kind -eq 'MenuItem' }
    Start-Sleep -Seconds 1
    $task = Wait-For $id { $_.Name -eq 'Task' -and $_.Kind -eq 'ComboBox' }
    foreach ($name in 'Comment', 'Edit', 'Form', 'Sign', 'Document') {
      $before = Get-Spot $id 60 110
      $buttons = @(Read-Elements $id | Where-Object Kind -eq 'Button' | ForEach-Object Name)
      (Get-Pattern $task $expand).Expand()
      (Get-Pattern (Wait-For $id { $_.Name -eq $name -and $_.Kind -eq 'ListItem' }) $selection).Select()
      (Get-Pattern $task $expand).Collapse()
      Start-Sleep -Milliseconds 900
      $after = Get-Spot $id 60 110
      $new = @(Read-Elements $id | Where-Object Kind -eq 'Button' | ForEach-Object Name | Where-Object { $_ -and $_ -notin $buttons })
      Verdict ($new.Count -gt 0) "the task $name has a bar" ($new -join ', ')
      Verdict ($before.Y -eq $after.Y -and $before.X -eq $after.X) 'and the page stays where it is' `
        "the field from $($before.X), $($before.Y) to $($after.X), $($after.Y)"
      $inside = Test-Inside $id
      Verdict $inside.Whole 'and the bar ends inside the window' $inside.Found
      Shoot "task-$($name.ToLowerInvariant())"
    }
    Push $id 600 40
    Type-Keys '+{F6}'
    $at = Get-Focus
    Verdict ($at -in ($new | ForEach-Object { "Button '$_'" })) 'Shift+F6 goes from the page to the bar above it' $at
  }
} finally {
  if (-not $told.HasExited) { Stop-Process -Id $id -Force }
  else { Verdict $false 'the window with the line is still there at the end' "it exited with $($told.ExitCode)" }
}

# What a person's window keeps: its size and the form of its tools, in one file, which is put aside first.
function Close-Window($one) {
  (Get-Pattern (Get-Window $one.Id) ([System.Windows.Automation.WindowPattern])).Close()
}
function Wait-Until-Closed($one) {
  if (-not $one.WaitForExit(20000)) { Stop-Process -Id $one.Id -Force; throw 'the window did not close' }
}
function Get-Size($one) {
  $at = (Get-Window $one.Id).Element.Current.BoundingRectangle
  "$($at.Width) by $($at.Height)"
}
$settings = Join-Path $env:LOCALAPPDATA 'quorra\settings.txt'
$aside = "$settings.aside-by-the-check"
if (Test-Path $settings) { Move-Item $settings $aside }
# What page one does not need, where a save goes among it, is kept in a file of its own.
$saving = Join-Path $env:LOCALAPPDATA 'quorra\settings-more.txt'
$savingAside = "$saving.aside-by-the-check"
if (Test-Path $saving) { Move-Item $saving $savingAside }
$unsaved = Join-Path $env:LOCALAPPDATA 'quorra\unsaved'
$unsavedAside = "$unsaved.aside-by-the-check"
if (Test-Path $unsaved) { Move-Item $unsaved $unsavedAside }
$mine = Join-Path ([IO.Path]::GetTempPath()) 'quorra-to-be-saved.pdf'
$besideMine = Join-Path ([IO.Path]::GetTempPath()) 'quorra-to-be-saved.edited*.pdf'
Remove-Item $besideMine -ErrorAction SilentlyContinue
New-Document $mine
$open = @()
try {
  Step 'the size kept' {
    $ribbon = { param($of) Wait-For $of.Id { $_.Name -eq 'Read' -and $_.Kind -eq 'TabItem' } 120 }
    $row = { param($of) Wait-For $of.Id { $_.Name -eq 'File' -and $_.Kind -eq 'MenuItem' } 60 }
    $one = Start-Window "`"$things`"" -Kept
    $script:open += $one
    $null = & $ribbon $one
    Set-Size $one.Id 900 700
    $left = Get-Size $one
    Close-Window $one
    Wait-Until-Closed $one
    $has = if (Test-Path $settings) { (Get-Content $settings) -join '; ' } else { 'no file' }
    Verdict (Test-Path $settings) 'a window that was given another size and closed keeps it in the settings file' $has

    # Two at once: one is given a size, the other the plain row, and they close together.
    $a = Start-Window "`"$things`"" -Kept
    $b = Start-Window "`"$things`"" -Kept
    $script:open += $a, $b
    $null = & $ribbon $a
    $null = & $ribbon $b
    $again = Get-Size $a
    Verdict ($again -eq $left) 'the next window has the size the last was left at' "$left, then $again"
    Press (Wait-For $b.Id { $_.Name -eq 'Small in One Row' -and $_.Kind -eq 'Button' })
    $null = & $row $b
    Set-Size $a.Id 820 640
    $left = Get-Size $a
    Close-Window $a
    Close-Window $b
    Wait-Until-Closed $a
    Wait-Until-Closed $b
    $third = Start-Window "`"$things`"" -Kept
    $script:open += $third
    $plain = & $row $third
    $again = Get-Size $third
    Verdict ($null -ne $plain -and $again -eq $left) 'of two that close together, the size of the one and the row of the other are both kept' `
      "$left and the row, then $again and $(if ($plain) { 'the row' } else { 'no row' })"
    Shoot 'settings-kept'
    Close-Window $third
    Wait-Until-Closed $third

    $was = Get-Content $settings -Raw
    $fresh = Start-Window "`"$things`""
    $script:open += $fresh
    $tab = & $ribbon $fresh
    Set-Size $fresh.Id 700 600
    Close-Window $fresh
    Wait-Until-Closed $fresh
    Verdict ($null -ne $tab -and (Get-Content $settings -Raw) -eq $was) '--as-delivered shows the ribbon again and leaves the file as it is' "$($tab.Kind) '$($tab.Name)'"

    $list = Join-Path ([IO.Path]::GetTempPath()) 'quorra-settings-list.txt'
    $asked = Start-Process -FilePath (Resolve-Path $Window).Path -ArgumentList '--settings' -PassThru -RedirectStandardOutput $list
    $null = $asked.Handle
    $script:open += $asked
    Wait-Until-Closed $asked
    $lines = @(Get-Content $list)
    Verdict ($asked.ExitCode -eq 0 -and $lines.Count -gt 3) '--settings lists the settings and opens no window' "it ended with $($asked.ExitCode): $($lines -join '; ')"
  }

  Step 'a setting changed in another window' {
    $a = Start-Window "`"$things`"" -Kept
    $b = Start-Window "`"$things`"" -Kept
    $script:open += $a, $b
    foreach ($of in $a, $b) {
      $null = Get-Spot $of.Id 0 0
      Set-Size $of.Id $wide 760
      Push $of.Id 600 40
      Type-Keys '^,'
      $null = Wait-Dialogue $of.Id 'Settings'
      Open-Page $of.Id 'Comments and Forms'
    }
    $there = Get-Setting $b.Id 'Name on your comments'
    $before = (Get-Pattern $there $value).Current.Value
    $line = Get-Setting $a.Id 'Name on your comments'
    $line.Element.SetFocus()
    (Get-Pattern $line $value).SetValue('Grace Hopper')
    Type-Keys '{ENTER}'
    $deadline = (Get-Date).AddSeconds(12)
    do { Start-Sleep -Milliseconds 500; $after = (Get-Pattern $there $value).Current.Value }
    while ($after -ne 'Grace Hopper' -and (Get-Date) -lt $deadline)
    Verdict ($before -ne $after -and $after -eq 'Grace Hopper') 'shows in the settings that are up in this one' "'$before', then '$after'"
    Shoot 'settings-in-two-windows'
    $has = @($settings, $saving | Where-Object { Test-Path $_ } | ForEach-Object { Get-Content $_ }) -join '; '
    Verdict ($has -match 'Grace Hopper') 'and is kept in the file' $has
    foreach ($of in $a, $b) {
      $null = Close-Dialogue $of.Id
      Close-Window $of
      Wait-Until-Closed $of
    }
  }

  # A person who has said nothing yet: the file of settings is a new one.
  if (Test-Path $settings) { Remove-Item $settings }
  if (Test-Path $saving) { Remove-Item $saving }
  $one = Start-Window "`"$mine`"" -Kept
  $open += $one
  $id = $one.Id
  Step 'the first save' {
    $null = Wait-For $id { $_.Name -eq 'Read' -and $_.Kind -eq 'TabItem' } 120
    Set-Size $id $wide 760
    $before = [IO.File]::ReadAllBytes($mine)
    Fill $id 'Ada'
    Type-Keys '^s'
    $into = Get-Button $id 'Into This File'
    $next = Get-Button $id 'Beside It'
    Verdict ($null -ne $into -and $null -ne $next) 'the first save asks where saves go' "'$($into.Name)' and '$($next.Name)'"
    Shoot 'save-asks'
    Verdict ([IO.File]::ReadAllBytes($mine).Length -eq $before.Length) 'and writes nothing before the answer' "$($before.Length) bytes"
    Press $into
    $said = Get-Text $id 'Saved*'
    $after = [IO.File]::ReadAllBytes($mine)
    $begins = $after.Length -gt $before.Length -and [Linq.Enumerable]::SequenceEqual([byte[]]$after[0..($before.Length - 1)], $before)
    Verdict ($null -ne $said -and $begins -and [Text.Encoding]::Latin1.GetString($after).Contains('(Ada)')) `
      'Into This File writes behind everything that was in the file' "'$($said.Name)', $($before.Length) bytes and then $($after.Length)"
    Shoot 'saved'
    $kept = if (Test-Path $saving) { (Get-Content $saving) -join '; ' } else { 'no file' }
    Verdict ($kept -match 'into-the-file') 'and the answer is kept' $kept
  }
  Step 'a save of a file another program holds' {
    $holds = [IO.File]::Open($mine, 'Open', 'Read', 'ReadWrite')
    try {
      $before = [IO.File]::ReadAllBytes($mine).Length
      Fill $id 'Grace'
      Type-Keys '^s'
      $said = Get-Text $id 'The file itself was left as it is.*'
      $asked = Get-Button $id 'Into This File' 1
      $written = @(Get-ChildItem $besideMine)
      Verdict ($null -ne $said -and $null -eq $asked -and $written.Count -eq 1 -and [IO.File]::ReadAllBytes($mine).Length -eq $before) `
        'it goes beside the file, which stays as it is, and nothing is asked again' "'$($said.Name)'; $($written.Name -join ', ')"
      Shoot 'saved-beside'
      Press (Get-Button $id 'Why[?]')
      $why = Get-Text $id '*another program has it open*'
      Verdict ($null -ne $why) 'and says why' "'$($why.Name)'"
      Type-Keys '{ESC}'
    } finally { $holds.Dispose() }
  }
  Step 'What I Changed' {
    Push $id 600 40
    Fill $id 'Hedy'
    Run-Command $id 'what i changed'
    $line = Get-Change $id '*Hedy*'
    $focus = Get-Focus
    Verdict ($null -ne $line -and $focus -like 'ListItem*Hedy*') 'the command shows the list with the keyboard on the newest line' "'$($line.Name)', the keyboard at $focus"
    if ($line) {
      $row = $line.Element.Current.BoundingRectangle
      $text = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text)
      $says = @($line.Element.FindAll('Descendants', $text) | Where-Object { $_.Current.Name -match 'Hedy|^Page' } | ForEach-Object { $_.Current.BoundingRectangle })
      Verdict ($says.Count -eq 2 -and $says[0].Left -eq $says[1].Left -and $says[1].Bottom -le $row.Bottom - 2) `
        'its second line begins beneath the first and ends inside the row' `
        "$(($says | ForEach-Object { "from $($_.Left) down to $($_.Bottom)" }) -join ', ') in a row down to $($row.Bottom)"
    }
    $edge = Measure-StepPicture $line
    Verdict ($edge -ge 150) 'a small picture of the place stands beside the line' "$edge pixels of the line round it"
    Shoot 'what-i-changed'
    $undo = Wait-For $id { $_.Name -eq 'Undo' -and $_.Kind -eq 'Button' }
    Verdict ($undo.Help -like 'Takes back:*Hedy*') 'Undo says what it will take back' "'$($undo.Help)'"
    Press (Get-Button $id 'Unfold *Hedy*')
    $out = Get-Change $id 'Take This One Out'
    Shoot 'what-i-changed-open'
    Click-On $out
    $line = Get-Change $id '*Hedy*taken out*'
    $has = Read-Field $id 'Grace'
    Verdict ($null -ne $line -and $has -eq 'Grace') 'a change taken out of the middle is gone from the page and struck through in the list' "'$($line.Name)'; the field has '$has'"
    $undo = Wait-For $id { $_.Name -eq 'Undo' -and $_.Kind -eq 'Button' }
    Press $undo
    $has = Read-Field $id 'Hedy'
    Verdict ($has -eq 'Hedy') 'and Undo brings it back' "the field has '$has'"
    Type-Keys '^y'
    $has = Read-Field $id 'Grace'
    Verdict ($has -eq 'Grace') 'Ctrl+Y takes it out again, which the field shows' "the field has '$has'"
    Type-Keys '^z'
    $has = Read-Field $id 'Hedy'
    Verdict ($has -eq 'Hedy') 'and Ctrl+Z brings it back' "the field has '$has'"
    Set-Clipboard -Value 'nothing yet'
    Click-On (Get-Change $id 'Copy the List')
    $copied = (Get-Clipboard) -join '; '
    Verdict ($copied -like '*Hedy*') 'the list is copied as text' $copied
    Shoot 'what-i-changed-after'
  }
  Step 'a window that is ended with a change in it' {
    # Written three seconds after the change, by a thread of its own; there may be one of an earlier change.
    Start-Sleep -Seconds 5
    $deadline = (Get-Date).AddSeconds(20)
    do { Start-Sleep -Seconds 1; $lists = @(Get-ChildItem $unsaved -Filter '*.list' -ErrorAction SilentlyContinue) }
    while ($lists.Count -eq 0 -and (Get-Date) -lt $deadline)
    Verdict ($lists.Count -gt 0) 'what is not saved is written down' "$($lists.Count) file(s) in $unsaved"
    $few = 'S-1-5-18', 'S-1-5-32-544', [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    $may = @(foreach ($place in @($unsaved) + $lists.FullName) {
        (Get-Acl $place).GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier]) | ForEach-Object { $_.IdentityReference.Value }
      }) | Sort-Object -Unique
    Verdict (-not ($may | Where-Object { $_ -notin $few })) 'where nobody but the person, the system and its administrators may look' ($may -join ', ')
    Stop-Process -Id $id -Force
    $null = $one.WaitForExit(20000)

    $script:again = Start-Window "`"$mine`"" -Kept
    $script:open += $again
    $script:id = $again.Id
    $back = Get-Button $id 'Put * Back' 120
    $look = Get-Button $id 'Look First'
    $away = Get-Button $id 'Throw Away'
    Verdict ($null -ne $back -and $null -ne $look -and $null -ne $away) 'the next window offers it, to be put back, looked at or thrown away' `
      "'$($back.Name)', '$($look.Name)', '$($away.Name)'"
    $has = Read-Field $id 'Ada'
    Verdict ($has -eq 'Ada') 'over the file as it was saved' "the field has '$has'"
    Shoot 'left-unsaved'
    Press $back
    $deadline = (Get-Date).AddSeconds(20)
    do { Start-Sleep -Milliseconds 500; $has = Read-Field $id } while ($has -ne 'Hedy' -and (Get-Date) -lt $deadline)
    Verdict ($has -eq 'Hedy') 'and puts it back' "the field has '$has'"
    Push $id 600 40
    Type-Keys '^s'
    $null = Get-Text $id 'Saved*'
    $text = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($mine))
    Start-Sleep -Seconds 1
    $left = @(Get-ChildItem $unsaved -Filter '*.list' -ErrorAction SilentlyContinue)
    Verdict ($text.Contains('(Hedy)') -and $left.Count -eq 0) 'and a save writes it into the file, after which nothing is kept' "$($left.Count) file(s) left"
    Shoot 'put-back'
    Close-Window $again
    Wait-Until-Closed $again
  }
} finally {
  $open | Where-Object { -not $_.HasExited } | ForEach-Object { Stop-Process -Id $_.Id -Force }
  if (Test-Path $unsaved) { Remove-Item $unsaved -Recurse }
  if (Test-Path $unsavedAside) { Move-Item $unsavedAside $unsaved }
  Remove-Item $mine, $besideMine -ErrorAction SilentlyContinue
  if (Test-Path $settings) { Remove-Item $settings }
  if (Test-Path $aside) { Move-Item $aside $settings }
  if (Test-Path $saving) { Remove-Item $saving }
  if (Test-Path $savingAside) { Move-Item $savingAside $saving }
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

# A letter somebody signed, and commented on since: two states of one file, a signature with a menu, and
# something to leave out of a copy that is sent.
$signed = Join-Path ([IO.Path]::GetTempPath()) 'quorra-signed-letter.pdf'
Copy-Item (Join-Path $PSScriptRoot '../crates/pdf-signature/tests/fixtures/signed/16-valid-then-comment-added.pdf') $signed

# A form whose signer allowed answers and signatures and nothing else, which is asked about before a change.
$certified = Join-Path ([IO.Path]::GetTempPath()) 'quorra-certified-form.pdf'
Copy-Item (Join-Path $PSScriptRoot '../crates/pdf-signature/tests/fixtures/signed/06-certified-form-filled-then-approved.pdf') $certified

# The name in the window's own bar, waited for.
function Get-Title([int]$process, [string]$wanted) {
  $deadline = (Get-Date).AddSeconds(20)
  do {
    $name = try { (Get-Window $process).Name } catch { '' }
    if ($name -like $wanted) { break }
    Start-Sleep -Milliseconds 500
  } while ((Get-Date) -lt $deadline)
  $name
}

# What a document says of itself typed into its row, the page's field asked for, and what a signed file adds:
# the ticks of a clean copy, its earlier states, the menu over its signature, and the question before a change
# its signer does not allow (ADRs 11312, 11330, 11332, 11388 and 11520).
function Show-Papers([string]$look) {
  $papers = Start-Window "`"$things`""
  $id = $papers.Id
  try {
    $null = Get-Spot $id 0 0
    Set-Size $id $wide 760
    Step "Go to Page in $look" {
      Push $id 600 40
      Run-Command $id 'go to page'
      $focus = Get-Focus
      Verdict ($focus -eq "Edit 'Page'") 'Go to Page puts the keyboard into the field with the number' "the keyboard at $focus"
      Type-Keys '2{ENTER}'
      $back = Wait-For $id { $_.Name -eq 'Back' -and $_.Kind -eq 'Button' -and $_.Status -ne 'Unavailable' }
      Verdict ($null -ne $back) 'and after it Back can be pressed' "'$($back.Name)' $($back.Status)"
      Press $back
      $page = Read-Page $id
      $ahead = Wait-For $id { $_.Name -eq 'Forward' -and $_.Kind -eq 'Button' -and $_.Status -ne 'Unavailable' }
      Verdict ($page.Words -eq '1' -and $null -ne $ahead) 'which goes back, and then Forward can' "page '$($page.Words)', '$($ahead.Name)' $($ahead.Status)"
    }
    Step "About in $look" {
      Push $id 600 40
      Run-Command $id 'about'
      $title = Get-Change $id 'Title:*'
      Verdict ($null -ne $title) 'About has a row for the title' "'$($title.Name)'"
      Click-On $title
      $line = Wait-For $id { $_.Name -eq 'Title' -and $_.Kind -eq 'Edit' }
      $focus = Get-Focus
      Verdict ($null -ne $line -and $focus -eq "Edit 'Title'") 'a click on it puts up a line with the keyboard in it' "the keyboard at $focus"
      Type-Keys 'Harbour Lights'
      Shoot "$look-about-typed"
      Type-Keys '{ENTER}'
      $title = Get-Change $id 'Title:*Harbour Lights*'
      $focus = Get-Focus
      Verdict ($null -ne $title -and $focus -like "ListItem 'Title:*") 'Enter makes that the title and gives the row the keyboard again' "'$($title.Name)', the keyboard at $focus"
      Shoot "$look-about"
      Type-Keys '^z'
      $title = Get-Change $id 'Title:*nothing yet*'
      Verdict ($null -ne $title) 'and Ctrl+Z takes it back, which the row shows' "'$($title.Name)'"
      Click-On $title
      $null = Wait-For $id { $_.Name -eq 'Title' -and $_.Kind -eq 'Edit' }
      Type-Keys 'Not This{ESC}'
      $title = Get-Change $id 'Title:*'
      Verdict ($title.Name -like '*nothing yet*') 'Escape leaves it as it was' "'$($title.Name)'"
    }
    Show-Settings $id $look
    Show-Notes $id $look
  } finally {
    if (-not $papers.HasExited) { Stop-Process -Id $id -Force }
  }

  $papers = Start-Window "`"$signed`""
  $id = $papers.Id
  try {
    $null = Wait-For $id { $_.Kind -eq 'TabItem' -or $_.Name -like 'Tools: *' } 120
    Set-Size $id $wide 760
    Step "a clean copy in $look" {
      Run-Command $id 'save a clean copy'
      $kinds = { $_.Kind -eq 'CheckBox' }
      $null = Wait-For $id $kinds
      $ticks = @(Read-Elements $id | Where-Object $kinds)
      Verdict ($ticks.Count -eq 5 -and -not ($ticks | Where-Object { -not $_.Name -or -not $_.Help })) `
        'a clean copy asks with five ticks, each with a name and a sentence' (($ticks | ForEach-Object Name) -join ', ')
      Shoot "$look-clean-copy"
      Type-Keys '{TAB} '
      $toggle = [System.Windows.Automation.TogglePattern]
      $part = Wait-For $id { $_.Name -eq 'Notes and fields become part of the page' -and $_.Kind -eq 'CheckBox' }
      $state = (Get-Pattern $part $toggle).Current.ToggleState
      Verdict ($state -eq 'On' -and (Get-Focus) -eq "CheckBox '$($part.Name)'") 'Tab goes to the second, and a space ticks it' "$state, the keyboard at $(Get-Focus)"
      $cut = @(Get-CutButtons $id $look)
      Verdict ($cut.Count -eq 0) 'and every word of its buttons can be read' ($cut -join '; ')
      Shoot "$look-clean-copy-ticked"
      Type-Keys '{ESC}'
    }
    Step "a password for a copy in $look" {
      Set-Clipboard -Value 'nothing of a password'
      Run-Command $id 'copy with a password'
      $go = { Wait-For $id { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq 'PrimaryButton' } }
      $first = Wait-For $id { $_.Name -eq 'Password' -and $_.Kind -eq 'Edit' }
      $focus = Get-Focus
      Verdict ($null -ne $first -and $first.Element.Current.IsPassword -and $focus -eq "Edit 'Password'") `
        'a copy with a password asks for one, in a line that shows none of it' "the keyboard at $focus"
      Verdict (-not (& $go).Element.Current.IsEnabled) 'and cannot go on without one' "'$((& $go).Name)'"
      Shoot "$look-password"
      Type-Keys 'nineteen herons{TAB}'
      $focus = Get-Focus
      Type-Keys 'nineteen heroes'
      $wrong = Get-Text $id '*not the same*' 3
      $held = -not (& $go).Element.Current.IsEnabled
      Verdict ($focus -eq "Edit 'The same again'" -and $held) 'Tab goes to the second line, and two that differ are not taken' "'$($wrong.Name)'"
      Shoot "$look-password-differs"
      Type-Keys '{BACKSPACE}{BACKSPACE}ns'
      Verdict ((& $go).Element.Current.IsEnabled) 'two that are the same are' "'$((& $go).Name)'"
      $shows = Wait-For $id { $_.Name -eq 'Show what I type' -and $_.Kind -eq 'CheckBox' }
      Type-Keys '{TAB} '
      $state = (Get-Pattern $shows ([System.Windows.Automation.TogglePattern])).Current.ToggleState
      Verdict ("$state" -eq 'On') 'Space on the tick beneath shows them' "$state"
      Shoot "$look-password-shown"
      foreach ($keys in '+{TAB}', '^a', '^c') { Type-Keys $keys }
      $copied = (Get-Clipboard) -join ''
      Verdict ($copied -eq 'nothing of a password') 'and even then none is copied' "the clipboard has $($copied.Length) letters"
      (Get-Pattern (Wait-For $id { $_.Name -eq 'More' -and $null -ne $_.Element.GetSupportedPatterns().Where({ $_ -eq $expand::Pattern })[0] }) $expand).Expand()
      $second = Wait-For $id { $_.Name -eq 'Second password' -and $_.Kind -eq 'Edit' }
      $held = Wait-For $id { $_.Name -eq 'Printing is not allowed' -and $_.Kind -eq 'CheckBox' }
      Verdict ($null -ne $second -and $second.Help -and $null -ne $held) 'More has a second password, with what it is for, and what the first does not allow' "$($second.Help)"
      (Get-Pattern $held ([System.Windows.Automation.TogglePattern])).Toggle()
      $why = Get-Text $id 'What is not allowed needs a second password*'
      Verdict ($null -ne $why -and -not (& $go).Element.Current.IsEnabled) 'a tick there needs the second password, which is said' "'$($why.Name)'"
      Shoot "$look-password-more"
      Type-Keys '{ESC}'
      $none = Wait-For $id { $_.Name -eq 'Password' -and $_.Kind -eq 'Edit' } 1
      Verdict ($null -eq $none) 'Escape leaves without a copy' "there: $($null -ne $none)"
    }
    Step "earlier states in $look" {
      Run-Command $id 'earlier states'
      $newest = Get-Change $id '*the file as it is on the disk*'
      $states = @(Read-Elements $id | Where-Object { $_.Kind -eq 'ListItem' -and $_.Name -match '^\d+: ' })
      Verdict ($null -ne $newest -and $states.Count -ge 2) 'the states of the file are listed, the newest first' (($states | ForEach-Object Name) -join ', ')
      Shoot "$look-earlier-states"
      (Get-Pattern $states[-1] $selection).Select()
      Press (Wait-For $id { $_.Name -eq 'Open' -and $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq 'PrimaryButton' })
      $title = Get-Title $id '*in state 1*'
      Verdict ($title -like '*in state 1 (read-only)*') 'the one that is chosen opens under a name that says which it is' "'$title'"
      Shoot "$look-earlier-state"
      Run-Command $id 'close tab'
      $title = Get-Title $id '*signed-letter.pdf ? page*'
      Verdict ($title -like '*signed-letter.pdf ? page*') 'and closed again the file itself is in front' "'$title'"
    }
    Step "the menu over a signature in $look" {
      $line = $null
      for ($at = 0; $at -lt 4 -and $null -eq $line; $at++) {
        Type-Keys '{TAB}'
        [Quorra.Hand]::MenuKey()
        Start-Sleep -Milliseconds 600
        $line = Wait-For $id { $_.Name -eq 'Show the Signed Version' -and $_.Kind -eq 'MenuItem' } 2
        if ($null -eq $line) { Type-Keys '{ESC}' }
      }
      Verdict ($null -ne $line) 'the menu key on a signature offers what was signed' "'$($line.Name)' after $at time(s) Tab"
      Shoot "$look-menu-signature"
      Press $line
      $title = Get-Title $id '*signed it*'
      Verdict ($title -like '*signed it (read-only)*') 'it opens under a name that says whose it is' "'$title'"
      $said = Get-Text $id '*signed*'
      Verdict ($null -ne $said) 'with a line above it that says what is shown' "'$($said.Name)'"
      Shoot "$look-as-signed"
    }
  } finally {
    if (-not $papers.HasExited) { Stop-Process -Id $id -Force }
  }

  $papers = Start-Window "`"$certified`""
  $id = $papers.Id
  try {
    $null = Wait-For $id { $_.Kind -eq 'TabItem' -or $_.Name -like 'Tools: *' } 120
    Set-Size $id $wide 760
    Step "a certified document in $look" {
      $button = { param($which) Wait-For $id { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq $which } }
      $retitle = {
        Click-On (Get-Change $id 'Title:*')
        $null = Wait-For $id { $_.Name -eq 'Title' -and $_.Kind -eq 'Edit' }
        Type-Keys 'Another Name{ENTER}'
      }
      Run-Command $id 'about'
      & $retitle
      $names = foreach ($which in 'PrimaryButton', 'SecondaryButton', 'CloseButton') { (& $button $which).Name }
      $wanted = 'Go On, Work on a Copy without Signatures, Leave It as It Is'
      Verdict (($names -join ', ') -eq $wanted) 'a change its signer does not allow is asked about, with three answers' ($names -join ', ')
      $cut = @(Get-CutButtons $id $look)
      Verdict ($cut.Count -eq 0) 'and every word of the three can be read' ($cut -join '; ')
      Shoot "$look-certified"
      Type-Keys '{ESC}'
      $title = Get-Change $id 'Title:*'
      Verdict ($title.Name -notlike '*Another Name*') 'Escape leaves the document as it is' "'$($title.Name)'"
      & $retitle
      Press (& $button 'PrimaryButton')
      $title = Get-Change $id 'Title:*Another Name*'
      Verdict ($title.Name -like '*Another Name*') 'and Go On makes the change' "'$($title.Name)'"
      $stale = Get-Text $id '*was not done*' 1
      Verdict ($null -eq $stale) 'and nothing says any more that it was not done' "'$($stale.Name)'"
      Shoot "$look-certified-changed"
    }
  } finally {
    if (-not $papers.HasExited) { Stop-Process -Id $id -Force }
  }
}

# A copy only chosen people can open (ADR 11549): who it is for, two of them from files in the system's own
# dialogue, which of them is oneself, and what the other may do. The certificates are of people who do not
# exist. With `-Whole` it is saved as well.
function Show-People([string]$look, [switch]$Whole) {
  $people = Join-Path $PSScriptRoot '../crates/pdf-pki/tests/people'
  $copy = Join-Path ([IO.Path]::GetTempPath()) 'quorra-for-certain-people.pdf'
  Remove-Item $copy -ErrorAction SilentlyContinue
  $one = Start-Window "`"$signed`""
  $id = $one.Id
  $button = { param($which) Wait-For $id { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq $which } }
  $tick = { param($called) Wait-For $id { $_.Name -like $called -and $_.Kind -eq 'CheckBox' } }
  $state = { param($of) if ($null -eq $of) { 'not there' } else { "$((Get-Pattern $of ([System.Windows.Automation.TogglePattern])).Current.ToggleState)" } }
  try {
    $null = Wait-For $id { $_.Kind -eq 'TabItem' -or $_.Name -like 'Tools: *' } 120
    Set-Size $id $wide 760
    Come-Forward $id
    Step "whom a copy is for in $look" {
      Run-Command $id 'copy for certain people'
      $you = & $tick 'You*'
      $focus = Get-Focus
      Verdict ((& $state $you) -eq 'On' -and $you.Help -and $focus -like "CheckBox 'You*") `
        'a copy for certain people begins with oneself, ticked, and the keyboard there' "$(& $state $you), the keyboard at $focus"
      $says = Get-Text $id '*Nobody has checked that a certificate belongs*'
      Verdict ($null -ne $says) 'that nobody has checked whose a certificate is stands over the list' "'$($says.Name)'"
      Shoot "$look-people"
      foreach ($name in 'anna', 'ben') {
        Press (& $button 'SecondaryButton')
        $asked = Give-Place (Resolve-Path (Join-Path $people "$name.cer")).Path "$look-people-$name"
        Verdict $asked.There "the system asks for the file of $name" "the keyboard at $($asked.Focus)"
        $there = & $tick "$name beispiel*"
        Verdict ((& $state $there) -eq 'On' -and $there.Help -like "From $name.cer*") 'whoever is in it is in the list, ticked' "'$($there.Name)', '$($there.Help)'"
      }
      Shoot "$look-people-chosen"
    }
    Step "what each may do in $look" {
      (Get-Pattern (Wait-For $id { $_.Name -eq 'More' -and $null -ne $_.Element.GetSupportedPatterns().Where({ $_ -eq $expand::Pattern })[0] }) $expand).Expand()
      (Get-Pattern (& $tick 'Say what each may do*') ([System.Windows.Automation.TogglePattern])).Toggle()
      Press (& $button 'PrimaryButton')
      $me = Wait-For $id { $_.Name -like 'Anna Beispiel*' -and $_.Kind -eq 'ListItem' }
      Verdict ($null -ne $me) 'which of them is oneself is asked next' "'$($me.Name)'"
      (Get-Pattern $me $selection).Select()
      Shoot "$look-people-me"
      Press (& $button 'PrimaryButton')
      $held = & $tick 'Ben Beispiel: Printing is not allowed*'
      Verdict ((& $state $held) -eq 'Off') 'and then what the other may not do, with nothing ticked' "'$($held.Name)' $(& $state $held)"
      Shoot "$look-people-each"
      if (-not $Whole) { Type-Keys '{ESC}' }
    }
    if ($Whole) {
      Step 'a copy for certain people is saved' {
        Press (& $button 'PrimaryButton')
        $asked = Give-Place $copy "$look-people-place"
        Verdict ($asked.There -and $asked.Proposed -like '*for-certain-people*') 'the system asks where that copy goes' "proposed '$($asked.Proposed)'"
        $says = Get-Text $id 'Only these people can open this copy: you and Ben Beispiel*' 40
        Verdict ($null -ne $says) 'the line says afterwards who can open it' "'$($says.Name)'"
        $bytes = if (Test-Path $copy) { [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($copy)) } else { '' }
        Verdict ($bytes -match '/Recipients') 'and the copy is there, for the holders of keys' "$($bytes.Length) bytes"
        Shoot "$look-people-saved"
      }
    }
  } finally {
    if (-not $one.HasExited) { Stop-Process -Id $id -Force }
    Remove-Item $copy -ErrorAction SilentlyContinue
  }
}
# *Make Smaller…* (ADRs 11587 and 11591), on a page of words and one of many strokes, which is what makes the file
# large. The strokes are another place for a block of a thousand each time, so that the file is soon written here
# and takes its time to be worked through there.
function New-Drawing([string]$path, [int]$blocks, [int]$pages = 2) {
  $words = 'BT /F0 24 Tf 60 240 Td (harbour lights over the water) Tj ET'
  $random = [Random]::new(1)
  $at = { param($most) ($random.NextDouble() * $most).ToString('f5', [Globalization.CultureInfo]::InvariantCulture) }
  $block = [Text.StringBuilder]::new()
  for ($one = 0; $one -lt 1000; $one++) { $null = $block.Append("$(& $at 600) $(& $at 250) m $(& $at 600) $(& $at 250) l S`n") }
  $strokes = [Text.StringBuilder]::new()
  for ($one = 0; $one -lt $blocks; $one++) {
    $null = $strokes.Append("q 1 0 0 1 $($one % 40) $([Math]::Floor($one / 40)) cm`n").Append($block).Append("Q`n")
  }
  # Each page after the first shows the same strokes.
  $drawn = '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Contents 6 0 R /Resources << >> >>'
  $more = @(for ($one = 2; $one -lt $pages; $one++) { $one + 6 })
  Write-Objects $path (@(
    '<< /Type /Catalog /Pages 2 0 R >>'
    "<< /Type /Pages /Kids [$((@(3, 4) + $more | ForEach-Object { "$_ 0 R" }) -join ' ')] /Count $pages >>"
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Contents 5 0 R /Resources << /Font << /F0 7 0 R >> >> >>'
    $drawn
    "<< /Length $($words.Length) >>`nstream`n$words`nendstream"
    "<< /Length $($strokes.Length) >>`nstream`n$strokes`nendstream"
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>') + @($more | ForEach-Object { $drawn }))
}
$drawing = Join-Path ([IO.Path]::GetTempPath()) 'quorra-drawing.pdf'
$drawings = Join-Path ([IO.Path]::GetTempPath()) 'quorra-many-drawings.pdf'
New-Drawing $drawing 10
New-Drawing $drawings 200
# An archive of this is some seconds in the making, which that of one page of strokes is not.
$long = Join-Path ([IO.Path]::GetTempPath()) 'quorra-pages-of-drawings.pdf'
New-Drawing $long 200 40
# The programs that work something out for a window of this check, of which one that is closed leaves none.
function Get-Workers { @(Get-Process quorra-transform-worker, pdf-difference-worker -ErrorAction SilentlyContinue) }
function Wait-Workers([bool]$there, [int]$seconds = 20) {
  $deadline = (Get-Date).AddSeconds($seconds)
  while ((Get-Workers).Count -gt 0 -ne $there -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 200 }
  (Get-Workers).Count -gt 0 -eq $there
}
function Get-Way([int]$process, [string]$called, [int]$seconds = 12) {
  Wait-For $process { $_.Name -like $called -and $_.Kind -eq 'RadioButton' } $seconds
}
function Get-Says([int]$process, [string]$wanted, [int]$seconds = 12) {
  Wait-For $process { $_.Name -like $wanted -and $_.Element.Current.AutomationId -eq 'SmallerSays' } $seconds
}
# In every look: a size comes, the keyboard stays where it is, a share opens, and the narrowest window. With
# `-Whole` once: a size that is typed, the copy that is saved, and the work that is stopped and that is closed over.
function Show-Smaller([string]$look, [switch]$Whole) {
  $copy = Join-Path ([IO.Path]::GetTempPath()) 'quorra-smaller-copy.pdf'
  Remove-Item $copy -ErrorAction SilentlyContinue
  $one = Start-Window "`"$drawing`""
  $id = $one.Id
  $again = $null
  $button = { param($which) Wait-For $id { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq $which } }
  try {
    $null = Wait-For $id { $_.Kind -eq 'TabItem' -or $_.Name -like 'Tools: *' } 120
    Set-Size $id $wide 760
    Come-Forward $id
    Step "the sizes of a smaller copy in $look" {
      Run-Command $id 'make smaller'
      $first = Get-Way $id 'Lose nothing*' 30
      $focus = Get-Focus
      Verdict ($first.Help -and (Test-Chosen $first) -and $focus -like "RadioButton 'Lose nothing*") `
        'the dialogue begins with the way that loses nothing, and the keyboard is there' "the keyboard at $focus"
      Type-Keys '{DOWN}'
      $good = Get-Way $id 'Good for the screen*'
      Verdict ((Test-Chosen $good) -and (Get-Focus) -like "RadioButton 'Good for the screen*") 'an arrow chooses the next' "'$($good.Name)'"
      $sized = Get-Way $id 'Good for the screen*% less' 90
      $focus = Get-Focus
      Verdict ($null -ne $sized -and $focus -like "RadioButton 'Good for the screen*% less'") `
        'its size comes, and the keyboard stays where it is' "the keyboard at $focus"
      $says = Get-Says $id '* becomes *'
      Verdict ($null -ne $says -and (& $button 'PrimaryButton').Element.Current.IsEnabled) 'what it comes to is said, and it can be saved' "'$($says.Name)'"
      $part = Wait-For $id { $_.Name -like 'Painting*' -and $_.Kind -eq 'Button' -and
        ($_.Element.GetSupportedPatterns() | Where-Object { $_ -eq $expand::Pattern }) }
      (Get-Pattern $part $expand).Expand()
      $largest = Get-Text $id 'Page 2, *'
      Verdict ($null -ne $largest -and (Get-Pattern $part $expand).Current.ExpandCollapseState -eq 'Expanded') `
        'a share opens, and its largest stand beneath it' "'$($part.Name)': '$($largest.Name)'"
      $cut = @(Get-CutButtons $id $look)
      Verdict ($cut.Count -eq 0) 'every word of its buttons can be read' ($cut -join '; ')
      Shoot "$look-smaller"
    }
    Step "a smaller copy in a narrow window in $look" {
      Set-Size $id 400 620
      $still = Get-Way $id 'Good for the screen*'
      $inside = Test-Inside $id
      Verdict ((Test-Chosen $still) -and $inside.Whole) 'in a narrow window the dialogue keeps its choice and its edge' $inside.Found
      (Get-Way $id 'Good for the screen*').Element.SetFocus()
      Shoot "$look-smaller-narrow"
      Type-Keys '{TAB}{TAB}{TAB}'
      Shoot "$look-smaller-narrow-more"
      if (-not $Whole) { Verdict (Close-Dialogue $id) 'and it closes' "the keyboard at $(Get-Focus)" }
    }
    if ($Whole) {
      Step 'a size that is typed' {
        Set-Size $id $wide 760
        (Get-Pattern (Get-Way $id 'At most*') $selection).Select()
        $line = Wait-For $id { $_.Name -eq 'Megabytes' -and $_.Kind -eq 'Edit' }
        $line.Element.SetFocus()
        Type-Keys '0.15'
        Type-Keys '^a'
        $says = Get-Says $id '* becomes *' 90
        $marked = ((Get-Pattern $line ([System.Windows.Automation.TextPattern])).GetSelection() | ForEach-Object { $_.GetText(-1) }) -join ''
        Verdict ($null -ne $says -and $marked -eq '0.15' -and (Get-Focus) -eq "Edit 'Megabytes'") `
          'a size that is typed is reached, and what is marked in its line stays marked' "'$($says.Name)', marked '$marked', the keyboard at $(Get-Focus)"
        Shoot "$look-smaller-at-most"
      }
      Step 'a smaller copy is saved' {
        (Get-Pattern (Get-Way $id 'Good for the screen*') $selection).Select()
        $null = Get-Says $id '* becomes *' 90
        (Get-Way $id 'Good for the screen*').Element.SetFocus()
        Type-Keys '{ENTER}'
        $asked = Give-Place $copy "$look-smaller-place"
        Verdict ($asked.There -and $asked.Typed -eq $copy) 'Enter goes on, and the system asks for the place' "proposed '$($asked.Proposed)'"
        $said = Get-Text $id 'Written: quorra-smaller-copy*' 30
        $gone = $null -eq (Get-Says $id '*' 1)
        Verdict ($null -ne $said -and $gone) 'the dialogue goes, and the line says what it came to' "'$($said.Name)'"
        $before, $after = (Get-Item $drawing).Length, $(if (Test-Path $copy) { (Get-Item $copy).Length } else { 0 })
        Verdict ($after -gt 0 -and $after -lt $before) 'the copy is there and smaller' "$before bytes became $after"
        Shoot "$look-smaller-saved"
      }
      Step 'what is next after a copy of an open document' {
        $had = @(Get-Process Quorra.App).Id
        Press (Get-Offer $id "Next$dots")
        $null = Get-Text $id 'What Next?'
        Shoot "$look-smaller-next"
        Press (& $button 'PrimaryButton')
        $new = $null
        for ($try = 0; $try -lt 60 -and $null -eq $new; $try++) {
          Start-Sleep -Milliseconds 500
          $new = Get-Process Quorra.App | Where-Object Id -notin $had | Select-Object -First 1
        }
        if ($null -eq $new) { throw 'no other window began' }
        try {
          $way = Get-Way $new.Id 'It looks the same in fifty years*' 120
          Verdict ($null -ne $way -and (Get-Title $id '*quorra-drawing*') -like '*quorra-drawing*') `
            'it begins in a window of its own, and the document stays in this one' "'$($way.Name)'"
          Shoot "$look-smaller-next-window"
        } finally { if (-not $new.HasExited) { Stop-Process -Id $new.Id -Force } }
      }
      if (Test-Path $copy) { Step 'a smaller copy is opened' {
        $script:again = Start-Window "`"$copy`""
        $id = $script:again.Id
        $null = Wait-For $id { $_.Name -eq 'Next Page' -and $_.Kind -eq 'Button' } 60
        $page = (Read-Page $id).Words
        Come-Forward $id
        Type-Keys '{PGDN}'
        Verdict ($page -eq '1' -and (Get-Title $id '*quorra-smaller-copy*') -like '*quorra-smaller-copy*') 'and it opens' "page '$page'"
        Shoot "$look-smaller-opened"
      } }
    }
  } finally {
    foreach ($open in $one, $script:again) { if ($null -ne $open -and -not $open.HasExited) { Stop-Process -Id $open.Id -Force } }
    $script:again = $null
    Remove-Item $copy -ErrorAction SilentlyContinue
  }
  if (-not $Whole) { return }

  $one = Start-Window "`"$drawings`""
  $id = $one.Id
  try {
    $null = Wait-For $id { $_.Kind -eq 'TabItem' } 120
    Set-Size $id $wide 760
    Come-Forward $id
    Step 'the work on a smaller copy is stopped' {
      (Get-Pattern (Get-Tab $id 'Document') $selection).Select()
      Press (Get-Button $id 'Make Smaller*')
      $null = Get-Way $id 'Lose nothing*% less' 60
      (Get-Pattern (Get-Way $id 'Good for the screen*') $selection).Select()
      $worked = Wait-Workers $true
      Press (& $button 'SecondaryButton')
      $says = Get-Says $id 'Stopped.*'
      $rests = Wait-Workers $false 10
      Verdict ($worked -and $null -ne $says -and $rests) 'from the tab Document it opens too, and Stop ends the work' "worked: $worked; '$($says.Name)'; $((Get-Workers).Count) still at it"
      Verdict ((Get-Focus) -like "RadioButton 'Good for the screen*") 'the keyboard goes from Stop to the way that is chosen' "the keyboard at $(Get-Focus)"
      Shoot "$look-smaller-stopped"
    }
    Step 'a dialogue for a smaller copy is closed while it works' {
      (Get-Pattern (Get-Way $id 'As small as can be read*') $selection).Select()
      $worked = Wait-Workers $true
      Shoot "$look-smaller-works"
      $closed = Close-Dialogue $id
      $rests = Wait-Workers $false 10
      Verdict ($worked -and $closed -and $rests) 'closed while it works, nothing goes on working' "worked: $worked, closed: $closed; $((Get-Workers).Count) still at it"
      $one.Refresh()
      Verdict ($one.Responding) 'and the window answers' ('{0:n0} MiB' -f ($one.WorkingSet64 / 1MB))
    }
  } finally {
    if (-not $one.HasExited) { Stop-Process -Id $id -Force }
  }
}
Show-Smaller 'light' -Whole

# *Make an Archive Copy…* in three steps, and the page before and after in the third (ADRs 11725 and 11726).
# Four pages, a small picture that is to be smoothed on the first and the third: an archive allows no smoothing, so
# those two look different in it. The second document has a script, which no profile without a loss lets go.
function New-Smoothed([string]$path) {
  $objects = @(
    '<< /Type /Catalog /Pages 2 0 R >>'
    '<< /Type /Pages /Kids [4 0 R 6 0 R 8 0 R 10 0 R] /Count 4 /MediaBox [0 0 500 800] /Resources << /XObject << /P 3 0 R >> >> >>'
    "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8 /ColorSpace /DeviceGray /Interpolate true /Filter /ASCIIHexDecode /Length 9 >>`nstream`n00FFFF00>`nendstream")
  for ($at = 0; $at -lt 4; $at++) {
    $content = if ($at % 2) { '0 0 1 rg 50 50 200 200 re f' } else { 'q 300 0 0 300 50 400 cm /P Do Q' }
    $objects += "<< /Type /Page /Parent 2 0 R /Contents $(5 + 2 * $at) 0 R >>"
    $objects += "<< /Length $($content.Length) >>`nstream`n$content`nendstream"
  }
  Write-Objects $path $objects
}
$smoothed = Join-Path ([IO.Path]::GetTempPath()) 'quorra-smoothed.pdf'
$scripted = Join-Path ([IO.Path]::GetTempPath()) 'quorra-with-a-script.pdf'
New-Smoothed $smoothed
Write-Objects $scripted @(
  '<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /JavaScript /JS (a) >> >>'
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>'
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>'
  "<< /Length 25 >>`nstream`n0 0 1 rg 10 10 50 50 re f`nendstream")
# What is on the screen where this element stands, as far as it is in sight among the rows of the dialogue.
function Read-Dots([int]$process, $one) {
  $rows = Wait-For $process { $_.Element.Current.AutomationId -eq 'SmallerRows' }
  $at = [System.Windows.Rect]::Intersect($one.Element.Current.BoundingRectangle, $rows.Element.Current.BoundingRectangle)
  if ($at.IsEmpty -or $at.Width -lt 20 -or $at.Height -lt 20) { throw "'$($one.Name)' is not in sight: $at" }
  $picture = [System.Drawing.Bitmap]::new([int]$at.Width, [int]$at.Height)
  $drawing = [System.Drawing.Graphics]::FromImage($picture)
  $drawing.CopyFromScreen([int]$at.Left, [int]$at.Top, 0, 0, $picture.Size)
  $drawing.Dispose()
  @{ Picture = $picture; At = $at }
}
# How many of every fourth dot each way differ between two of them.
function Measure-Change($before, $after) {
  $changed = 0
  $to_x = [Math]::Min($before.Picture.Width, $after.Picture.Width)
  $to_y = [Math]::Min($before.Picture.Height, $after.Picture.Height)
  for ($x = 0; $x -lt $to_x; $x += 4) {
    for ($y = 0; $y -lt $to_y; $y += 4) {
      if ($before.Picture.GetPixel($x, $y) -ne $after.Picture.GetPixel($x, $y)) { $changed++ }
    }
  }
  $changed
}
function Get-Seen([int]$process, [string]$called, [int]$seconds = 20) {
  Wait-For $process { $_.Name -eq $called -and $_.Kind -eq 'Image' } $seconds
}
function Test-NoSteps([int]$process) {
  for ($look = 0; $look -lt 20; $look++) {
    if (-not (Read-Elements $process | Where-Object { $_.Element.Current.AutomationId -eq 'SmallerSays' })) { return $true }
    Start-Sleep -Milliseconds 300
  }
  $false
}
# In every look, by the keyboard alone: the steps, a loss that opens its page, the page held as it is now, and the
# narrowest window. With `-Whole` once: the pointer held, the tick and the next page, the file that is written and
# what can be done with it, a document that asks, and the work that is stopped and that is closed over.
function Show-Archive([string]$look, [switch]$Whole) {
  $copy = Join-Path ([IO.Path]::GetTempPath()) 'quorra-archive-copy.pdf'
  Remove-Item $copy -ErrorAction SilentlyContinue
  $one = Start-Window "`"$smoothed`""
  $id = $one.Id
  $button = { param($which) Wait-For $id { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq $which } }
  $fifty = 'It looks the same in fifty years*'
  try {
    $null = Wait-For $id { $_.Kind -eq 'TabItem' -or $_.Name -like 'Tools: *' } 120
    Set-Size $id $wide 760
    Come-Forward $id
    Step "the three steps of an archive in $look" {
      Run-Command $id 'make an archive copy'
      $first = Get-Way $id $fifty 30
      $focus = Get-Focus
      Verdict ((Test-Chosen $first) -and $first.Help -and $focus -like "RadioButton 'It looks the same in fifty years*") `
        'the first step asks what for, and the keyboard is on what is chosen' "the keyboard at $focus"
      $barred = Wait-For $id { $_.Name -like 'And it can be read aloud*' }
      Verdict ($null -ne $barred -and -not $barred.Element.Current.IsEnabled -and $barred.Help -like '*heading*') `
        'a kind this document cannot become is greyed and says why' "$($barred.Kind) '$($barred.Name)': '$($barred.Help)'"
      Type-Keys '{TAB}{TAB}'
      Verdict ((Get-Focus) -like "* 'And it can be read aloud*") 'and the keyboard comes to it, so that it is heard' "the keyboard at $(Get-Focus)"
      Shoot "$look-archive-what"
      Type-Keys '{ENTER}'
      $may = Get-Way $id 'No loss at all*'
      Verdict ($null -ne $may -and (Get-Focus) -like "RadioButton 'No loss at all*") 'Enter goes on to what may be lost' "the keyboard at $(Get-Focus)"
      Type-Keys '{DOWN}'
      Verdict (Test-Chosen (Get-Way $id 'As shown*')) 'an arrow chooses the next' "the keyboard at $(Get-Focus)"
      Shoot "$look-archive-may"
      Type-Keys '{ENTER}'
      $says = Get-Says $id 'The archive is ready*' 120
      $differ = Get-Text $id '2 of 4 pages look different*' 120
      Verdict ($null -ne $says -and $null -ne $differ -and (& $button 'PrimaryButton').Element.Current.IsEnabled) `
        'the third makes the archive, and says what is lost and which pages look different' "'$($says.Name)', '$($differ.Name)'"
      Verdict ((Get-Focus) -like "Button '3. What will be lost*") 'the keyboard is on the step' "the keyboard at $(Get-Focus)"
      $cut = @(Get-CutButtons $id $look)
      Verdict ($cut.Count -eq 0) 'every word of its buttons can be read' ($cut -join '; ')
      Shoot "$look-archive-lost"
    }
    Step "a page before and after in $look" {
      Type-Keys '{TAB}'
      $loss = Get-Focus
      Type-Keys ' '
      $will = Get-Seen $id 'Page 1 as it will be'
      Start-Sleep -Seconds 1
      Verdict ($null -ne $will -and (Get-Focus) -eq "Image 'Page 1 as it will be'" -and $will.Help -like 'It looks different*') `
        'a loss opens its page, as it will be, and says where it differs' "from $loss to $(Get-Focus): '$($will.Help)'"
      Shoot "$look-archive-page"
      $before = Read-Dots $id $will
      [Quorra.Hand]::Key(0x20, $true)
      try {
        $now = Get-Seen $id 'Page 1 as it is now' 5
        Start-Sleep -Milliseconds 700
        $held = Read-Dots $id $now
        Shoot "$look-archive-held"
      } finally { [Quorra.Hand]::Key(0x20, $false) }
      $again = Get-Seen $id 'Page 1 as it will be' 5
      $changed = Measure-Change $before $held
      Verdict ($null -ne $now -and $null -ne $again -and $changed -gt 200) 'the space bar held shows it as it is now, and let go as it will be' "$changed dots changed"
      if ($Whole) {
        $x, $y = [int]($before.At.Left + $before.At.Width / 2), [int]($before.At.Bottom - 40)
        [Quorra.Hand]::Hold($x, $y, $true)
        $now = Get-Seen $id 'Page 1 as it is now' 5
        [Quorra.Hand]::Hold($x, $y, $false)
        $again = Get-Seen $id 'Page 1 as it will be' 5
        Verdict ($null -ne $now -and $null -ne $again) 'the pointer held on it does the same' "down: $($null -ne $now), up: $($null -ne $again)"
        $tick = Wait-For $id { $_.Name -eq 'Show the page as it is now' -and $_.Kind -eq 'CheckBox' }
        (Get-Pattern $tick ([System.Windows.Automation.TogglePattern])).Toggle()
        $ticked = Get-Seen $id 'Page 1 as it is now' 5
        Press (Get-Button $id 'Next page of the list*')
        $third = Get-Seen $id 'Page 3 as it is now'
        Verdict ($null -ne $ticked -and $null -ne $third) 'a tick does it for good, and the next page that differs is the third' "'$($ticked.Name)', '$($third.Name)'"
        Shoot "$look-archive-next"
        (Get-Pattern $tick ([System.Windows.Automation.TogglePattern])).Toggle()
      }
      Set-Size $id 400 620
      $inside = Test-Inside $id
      Verdict $inside.Whole 'in a narrow window the page ends inside it' $inside.Found
      Shoot "$look-archive-page-narrow"
      Type-Keys '{ESC}'
      $list = Get-Text $id '2 of 4 pages look different*' 5
      Verdict ($null -ne $list -and (Get-Focus) -eq $loss) 'Escape goes back to the list, where one came from' "the keyboard at $(Get-Focus)"
      Shoot "$look-archive-narrow"
      Type-Keys '{ESC}'
      $gone = Test-NoSteps $id
      $rests = Wait-Workers $false 10
      Verdict ($gone -and $rests -and -not (Test-Path $copy)) 'and once more out of the dialogue, with nothing written and nothing at work' "gone: $gone; $((Get-Workers).Count) still at it"
      Set-Size $id $wide 760
    }
    if ($Whole) {
      Step 'an archive is written' {
        (Get-Pattern (Get-Tab $id 'Document') $selection).Select()
        Press (Get-Button $id 'Make an Archive Copy*')
        $null = Get-Way $id $fifty 30
        # The dialogue comes with the keyboard on its row; the press was made elsewhere.
        Start-Sleep -Seconds 1
        Type-Keys '{ENTER}'
        $shown = Test-Chosen (Get-Way $id 'As shown*')
        Type-Keys '{ENTER}'
        $null = Get-Says $id 'The archive is ready*' 120
        Verdict $shown 'from the tab Document it opens too, at what was chosen last' "As shown: $shown"
        Type-Keys '{ENTER}'
        $asked = Give-Place $copy "$look-archive-place"
        $said = Get-Text $id 'Written: quorra-archive-copy*' 30
        $part = (Test-Path $copy) -and [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($copy)).Contains('pdfaid:part')
        Verdict ($asked.There -and $null -ne $said -and $part -and (Test-NoSteps $id)) 'Enter asks for the place, and the line says what was written' "proposed '$($asked.Proposed)': '$($said.Name)'"
        Verdict ($null -eq (Get-Button $id "Next$dots" 1)) 'nothing is offered to be done next that would spoil an archive' "'$((Get-Button $id "Next$dots" 1).Name)'"
        Shoot "$look-archive-written"
      }
      Step 'the new file in its folder' {
        $folders = New-Object -ComObject Shell.Application
        # The place for passing files can be told in short names, and the folder answers in whole ones.
        $leaf = Split-Path -Leaf $copy
        $shown = {
          $seen = 'no folder'
          for ($try = 0; $try -lt 15; $try++) {
            Start-Sleep -Seconds 1
            foreach ($folder in @($folders.Windows())) {
              $names = @(try { $folder.Document.SelectedItems() | ForEach-Object { Split-Path -Leaf $_.Path } } catch { })
              $listed = @(try { $folder.Document.Folder.Items() | ForEach-Object { Split-Path -Leaf $_.Path } } catch { })
              if ($names -contains $leaf) { return @{ Chosen = $true; Found = 'chosen' } }
              $seen = "$($folder.LocationURL), which lists it: $($listed -contains $leaf); chosen: '$($names -join ', ')'"
            }
          }
          @{ Chosen = $false; Found = $seen }
        }
        $away = { foreach ($folder in @($folders.Windows())) { $folder.Quit() }; Start-Sleep -Seconds 2 }
        Press (Get-Offer $id 'Show in Folder')
        $first = & $shown
        Shoot "$look-archive-folder"
        & $away
        # The first folder of a machine just started can come up with nothing chosen in it, whoever asked for it:
        # the second is the one that is judged, beside what Windows itself does when it is told to choose the file.
        Press (Get-Offer $id 'Show in Folder')
        $second = & $shown
        Shoot "$look-archive-folder-again"
        & $away
        Start-Process explorer.exe "/select,`"$copy`""
        $own = & $shown
        & $away
        $found = "the first: $($first.Found); the second: $($second.Found); by explorer /select: $($own.Found)"
        if ($second.Chosen -or $own.Chosen -or $second.Found -eq 'no folder') {
          Verdict $second.Chosen 'Show in Folder shows it chosen in its folder' $found
        } else {
          Verdict $true 'Show in Folder opens its folder, where this Windows chooses nothing for its own command either' $found
        }
      }
      Step 'the new file is sent' {
        Come-Forward $id
        $sends = Get-Button $id "Send$dots" 2
        if ($null -eq $sends) { Write-Host 'this Windows has no sheet for sending, and it is not offered' }
        else {
          $tops = { @([System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }) }
          $had = & $tops
          Press $sends
          Start-Sleep -Seconds 4
          Write-Host "windows that came: $((& $tops | Where-Object { $_ -notin $had }) -join ', ')"
          Shoot "$look-archive-send"
          $failed_to = Get-Text $id '*was not sent*' 1
          Verdict ($null -eq $failed_to) "Send$dots asks Windows for its sheet" "'$($failed_to.Name)'"
          Type-Keys '{ESC}'
        }
      }
    }
  } finally {
    if (-not $one.HasExited) { Stop-Process -Id $id -Force }
    Remove-Item $copy -ErrorAction SilentlyContinue
  }
  if (-not $Whole) { return }

  $one = Start-Window "`"$scripted`""
  $id = $one.Id
  try {
    Step 'an archive that something stands in the way of' {
      $null = Get-Tab $id 'Document'
      Set-Size $id $wide 760
      Come-Forward $id
      Run-Command $id 'make an archive copy'
      $null = Get-Way $id $fifty 30
      Type-Keys '{ENTER}'
      $null = Get-Way $id 'No loss at all*'
      Type-Keys '{ENTER}'
      $asks = Get-Says $id 'Something stands in the way*' 120
      $answer = Get-Way $id 'Go on: *'
      Shoot "$look-archive-asks"
      Verdict ($null -ne $asks -and $null -ne $answer -and -not (& $button 'PrimaryButton').Element.Current.IsEnabled) `
        'the third step asks, and cannot be saved yet' "'$($asks.Name)': '$($answer.Name)'"
      (Get-Pattern $answer $selection).Select()
      $ready = Get-Says $id 'The archive is ready*' 120
      Verdict ($null -ne $ready) 'an answer lets it go on' "'$($ready.Name)'"
      Set-Clipboard -Value 'nothing'
      Press (Get-Button $id 'Copy as a command*')
      Start-Sleep -Seconds 1
      $line = Get-Clipboard -Raw
      Verdict ($line -like '*quorra-transform* archive *') 'Copy as a command puts the line on the clipboard' "'$line'"
      Shoot "$look-archive-answered"
      $null = Close-Dialogue $id
    }
  } finally {
    if (-not $one.HasExited) { Stop-Process -Id $id -Force }
  }

  $one = Start-Window "`"$long`""
  $id = $one.Id
  try {
    Step 'the work on an archive is stopped' {
      $null = Get-Tab $id 'Document'
      Set-Size $id $wide 760
      Come-Forward $id
      Run-Command $id 'make an archive copy'
      $null = Get-Way $id $fifty 30
      Type-Keys '{ENTER}'
      $null = Get-Way $id 'No loss at all*'
      Type-Keys '{ENTER}'
      $worked = Wait-Workers $true
      Press (Wait-For $id { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq 'SecondaryButton' -and $_.Element.Current.IsEnabled })
      $says = Get-Says $id '*Press a step to go on.'
      $rests = Wait-Workers $false 10
      Verdict ($worked -and $null -ne $says -and $rests) 'Stop ends it, and says how to go on' "worked: $worked; '$($says.Name)'; $((Get-Workers).Count) still at it; the keyboard at $(Get-Focus)"
      Shoot "$look-archive-stopped"
    }
    Step 'the steps are closed while an archive is made' {
      $back = Get-Button $id '2. What may be lost?*' 2
      if ($null -eq $back) {
        # The step before this one closed them where it failed.
        Run-Command $id 'make an archive copy'
        $back = Get-Button $id '2. What may be lost?*'
      }
      Press $back
      $null = Get-Way $id 'No loss at all*'
      Start-Sleep -Milliseconds 500
      Press (& $button 'PrimaryButton')
      $worked = Wait-Workers $true
      Type-Keys '{ESC}'
      $gone = Test-NoSteps $id
      $rests = Wait-Workers $false 10
      Verdict ($worked -and $gone -and $rests) 'Escape closes them, and nothing goes on working' "worked: $worked, closed: $gone; $((Get-Workers).Count) still at it"
      $one.Refresh()
      Verdict ($one.Responding) 'and the window answers' ('{0:n0} MiB' -f ($one.WorkingSet64 / 1MB))
    }
  } finally {
    if (-not $one.HasExited) { Stop-Process -Id $id -Force }
  }

  $one = Start-Window @()
  $id = $one.Id
  try {
    Step 'an archive from its tile' {
      $tile = Wait-For $id { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq 'errand-archive' } 120
      Set-Size $id $wide 760
      Come-Forward $id
      $tile.Element.SetFocus()
      Type-Keys '{ENTER}'
      $asked = Give-Place $smoothed "$look-archive-which"
      $first = Get-Way $id $fifty 60
      Verdict ($asked.There -and $null -ne $first -and (Get-Window $id).Name -eq 'quorra') 'the three steps come over the window without a document' "'$($first.Name)'"
      Shoot "$look-archive-tile"
      $null = Close-Dialogue $id
      Verdict ((Get-Focus) -eq "Button 'Make an Archive Copy$dots'") 'once they are closed the keyboard is on the tile again' "the keyboard at $(Get-Focus)"
    }
  } finally {
    if (-not $one.HasExited) { Stop-Process -Id $id -Force }
  }
}
Show-Archive 'light' -Whole

# The list of files has every file a document carries, once it is opened (ADR 11687): one of the document's own and
# one that a comment on the second page holds.
function Show-Files {
  $carrying = Join-Path ([IO.Path]::GetTempPath()) 'quorra-two-files.pdf'
  Write-Objects $carrying @(
    '<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(tide.txt) 5 0 R] >> >> >>'
    '<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>'
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Resources << >> >>'
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Resources << >> /Annots [7 0 R] >>'
    '<< /Type /Filespec /F (tide.txt) /UF (tide.txt) /EF << /F 6 0 R >> >>'
    "<< /Type /EmbeddedFile /Length 4 >>`nstream`nhigh`nendstream"
    '<< /Type /Annot /Subtype /FileAttachment /Rect [60 200 80 220] /Contents (moon) /FS 8 0 R >>'
    '<< /Type /Filespec /F (moon.txt) /UF (moon.txt) /EF << /F 9 0 R >> >>'
    "<< /Type /EmbeddedFile /Length 4 >>`nstream`nfull`nendstream")
  $one = Start-Window "`"$carrying`""
  $id = $one.Id
  try {
    Step 'the list of every file' {
      $null = Wait-For $id { $_.Kind -eq 'TabItem' } 120
      Set-Size $id $wide 760
      Push-Paper $id
      Type-Keys '{F4}'
      $choice = Wait-For $id { $_.Name -eq 'Panel' -and $_.Kind -eq 'ComboBox' }
      (Get-Pattern $choice $expand).Expand()
      (Get-Pattern (Wait-For $id { $_.Name -eq 'Files' -and $_.Kind -eq 'ListItem' }) $selection).Select()
      (Get-Pattern $choice $expand).Collapse()
      $own = Wait-For $id { $_.Name -like '*tide.txt*' -and $_.Kind -eq 'ListItem' }
      $other = Wait-For $id { $_.Name -like '*moon.txt*' -and $_.Kind -eq 'ListItem' } 20
      Verdict ($null -ne $own -and $null -ne $other -and (Read-Page $id).Words -eq '1') `
        'the list of files has the one of a page that was not shown too' "'$($own.Name)', '$($other.Name)'"
      Shoot 'panel-files'
    }
  } finally {
    if (-not $one.HasExited) { Stop-Process -Id $id -Force }
    Remove-Item $carrying -ErrorAction SilentlyContinue
  }
}
Show-Files

# One thing with a file (ADRs 11657 to 11659 and 11685): the tiles of a window without a document, an errand done
# there without a page, and what is offered at its end. With `-Whole` once: the file is opened, one is begun on the
# command line in each of its three ways, and a word that names none.
function Show-Errands([string]$look, [switch]$Whole) {
  $copy = Join-Path ([IO.Path]::GetTempPath()) 'quorra-errand-copy.pdf'
  Remove-Item $copy -ErrorAction SilentlyContinue
  $names = "Make Smaller$dots", "Make an Archive Copy$dots", "Black Out$dots"
  $tiles = { @(Read-Elements $id | Where-Object { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -like 'errand-*' }) }
  $script:began = @()
  try {
    $one = Start-Window @()
    $script:began += $one
    $id = $one.Id
    Step "the tiles in $look" {
      $first = Wait-For $id { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq 'errand-smaller' } 120
      Set-Size $id $wide 760
      Come-Forward $id
      $has = & $tiles
      Verdict ((($has | ForEach-Object Name) -join '|') -eq ($names -join '|') -and -not ($has | Where-Object { -not $_.Help })) `
        'a window without a document has a tile for each errand, each with its sentence' (($has | ForEach-Object { "$($_.Name) $($_.Help)" }) -join ' | ')
      $inside = Test-Inside $id
      Verdict $inside.Whole 'the tiles end inside the window' $inside.Found
      (Get-Button $id "Open$dots").Element.SetFocus()
      $went = foreach ($key in '{TAB}', '{RIGHT}', '{RIGHT}', '{LEFT}', '{TAB}') { Type-Keys $key; Get-Focus }
      $wanted = "Button '$($names[0])'", "Button '$($names[1])'", "Button '$($names[2])'", "Button '$($names[1])'"
      Verdict ((($went | Select-Object -First 4) -join '|') -eq ($wanted -join '|') -and $went[4] -notin $wanted) `
        'the tiles are one stop of Tab, with the arrows between them' ($went -join ', then ')
      Shoot "$look-errands"
      Set-Size $id 400 700
      $has = & $tiles
      $inside = Test-Inside $id
      $tops = @($has | ForEach-Object { $_.Element.Current.BoundingRectangle.Top } | Select-Object -Unique)
      Verdict ($inside.Whole -and $tops.Count -eq 3) 'in a narrow window they stand beneath each other' "$($inside.Found); tops at $($tops -join ', ')"
      Shoot "$look-errands-narrow"
      Set-Size $id $wide 760
    }
    Step "a smaller copy without a document in $look" {
      (& $tiles)[0].Element.SetFocus()
      Type-Keys '{ENTER}'
      $asked = Give-Place $drawing "$look-errands-which"
      Verdict ($asked.There -and $asked.Typed -eq $drawing) 'a tile pressed with the keyboard asks for its file' "'$($asked.Typed)'"
      $way = Get-Way $id 'Lose nothing*' 60
      $title = (Get-Window $id).Name
      Verdict ($null -ne $way -and $title -eq 'quorra') 'the dialogue comes over this window, which shows no document' "'$($way.Name)', the title '$title'"
      Shoot "$look-errands-smaller"
      if (-not $Whole) {
        $null = Close-Dialogue $id
        $focus = Get-Focus
        Verdict ($focus -eq "Button '$($names[0])'") 'once it is closed the keyboard is on its tile again' "the keyboard at $focus"
        return
      }
      (Get-Pattern (Get-Way $id 'Good for the screen*') $selection).Select()
      $null = Get-Says $id '* becomes *' 90
      (Get-Way $id 'Good for the screen*').Element.SetFocus()
      Type-Keys '{ENTER}'
      $asked = Give-Place $copy "$look-errands-place"
      $said = Get-Text $id '*quorra-errand-copy*' 60
      $focus = Get-Focus
      $offers = @('Open', 'Show in Folder', "Next$dots" | ForEach-Object { Get-Offer $id $_ })
      $sends = Get-Button $id "Send$dots" 1
      Verdict ((Test-Path $copy) -and $null -ne $said -and $offers.Count -eq 3) 'at its end a line says what was written and what can be done with it' "'$($said.Name)'; $(($offers | ForEach-Object Name) -join ', ')"
      Write-Host "Send$dots is there: $($null -ne $sends)"
      Verdict ($focus -eq "Button '$($names[0])'") 'and the keyboard is on its tile again' "the keyboard at $focus"
      $under = (& $tiles)[0].Element.Current.BoundingRectangle.Top -gt $said.Element.Current.BoundingRectangle.Bottom
      Verdict $under 'the line covers none of the tiles' "above them: $under"
      Shoot "$look-errands-done"
    }
    if (-not $Whole) { return }
    Step 'what is next with the new file' {
      Press (Get-Offer $id "Next$dots")
      $title = Get-Text $id 'What Next?'
      $rows = @(Read-Elements $id | Where-Object { $_.Name -in $names -and $_.Kind -in 'RadioButton', 'ListItem' } | ForEach-Object Name)
      Verdict ($null -ne $title -and $rows -contains $names[1] -and $rows -notcontains $names[0]) 'Next offers the others and not the one just done' ($rows -join ', ')
      Shoot "$look-errands-next"
      $null = Close-Dialogue $id
      Press (Get-Offer $id 'Open')
      $title = Get-Title $id '*quorra-errand-copy*' 30
      Wait-Paper $id
      $page = Read-Page $id
      Verdict ($title -like '*quorra-errand-copy*' -and $page.Words -eq '1') 'Open shows the new file in this window' "'$title', page '$($page.Words)'"
      Come-Forward $id
      Shoot "$look-errands-opened"
      Push-Paper $id
      Run-Command $id 'next document'
      $still = Get-Title $id '*quorra-errand-copy*'
      Verdict ($still -like '*quorra-errand-copy*') 'and the file it was made of is no tab beside it' "'$still'"
    }
    Step 'an errand begun on the command line' {
      $one = Start-Window '--errand', 'smaller', "`"$drawing`""
      $script:began += $one
      $id = $one.Id
      $way = Get-Way $id 'Lose nothing*' 120
      Verdict ($null -ne $way) '--errand smaller begins with the dialogue' "'$($way.Name)'"
      Close-Dialogue $id | Out-Null
      $one = Start-Window '--errand', 'archive', "`"$drawing`""
      $script:began += $one
      $id = $one.Id
      $way = Get-Way $id 'It looks the same in fifty years*' 120
      $focus = Get-Focus
      Verdict ($null -ne $way) '--errand archive begins with the three steps' "'$($way.Name)', the keyboard at $focus"
      Come-Forward $id
      Shoot "$look-errands-archive"
      $one = Start-Window '--errand', 'black-out', "`"$drawing`""
      $script:began += $one
      $id = $one.Id
      $says = Get-Text $id 'Drag over words*' 120
      Verdict ($null -ne $says) '--errand black-out opens the document with the tool in the hand' "'$($says.Name)'"
      Come-Forward $id
      Shoot "$look-errands-black-out"
      $one = Start-Window '--errand', 'fold', "`"$drawing`""
      $script:began += $one
      $says = Get-Text $one.Id '--errand is followed by*' 120
      Verdict ($says.Name -like '*smaller, archive, black-out') 'a word that names none is answered with those that do' "'$($says.Name)'"
    }
  } finally {
    $script:began | Where-Object { $_ -and -not $_.HasExited } | ForEach-Object { Stop-Process -Id $_.Id -Force }
    $script:began = @()
    Remove-Item $copy -ErrorAction SilentlyContinue
  }
}
Show-Errands 'light' -Whole

Show-Papers 'light'
Show-People 'light' -Whole
Show-Comments 'light'

# As many comments as a long review of a book leaves, and more: they come while the window goes on, and the
# last of them is a key away.
$many = Join-Path ([IO.Path]::GetTempPath()) 'quorra-many-comments.pdf'
New-Commented $many 1000 50
$papers = Start-Window "`"$many`""
$id = $papers.Id
try {
  Step 'fifty thousand comments' {
    $null = Wait-For $id { $_.Kind -eq 'TabItem' -or $_.Name -like 'Tools: *' } 60
    Set-Size $id $wide 760
    Run-Command $id 'all comments'
    $began = Get-Date
    $all = Wait-Status $id '50000 comments' 90
    $took = ((Get-Date) - $began).TotalSeconds
    Verdict ($null -ne $all) 'fifty thousand comments are read into the list' ('{0:n1} s' -f $took)
    Type-Keys '{DOWN}'
    Type-Keys '{END}'
    $focus = Get-Focus
    for ($look = 0; $look -lt 20 -and $focus -notlike '*word 50000*'; $look++) { Start-Sleep -Milliseconds 300; $focus = Get-Focus }
    Verdict ($focus -like "ListItem '*word 50000'") 'End goes to the last of them' "the keyboard at $focus"
    Shoot 'comments-many'
    (Get-Over $id 'CommentSearch').Element.SetFocus()
    $began = Get-Date
    Type-Keys 'word 49999'
    $one = Wait-Status $id '1 of 50000 comments' 30
    $took = ((Get-Date) - $began).TotalSeconds
    Verdict ($null -ne $one) 'and a search finds one among them' ('{0:n1} s with the typing' -f $took)
    Type-Keys '{ESC}'
    $all = Wait-Status $id '50000 comments' 30
    Verdict ($null -ne $all) 'and gives them all back' "'$($all.Name)'"
    $papers.Refresh()
    Verdict ($papers.Responding) 'the window still answers' ('{0:n0} MiB' -f ($papers.WorkingSet64 / 1MB))
  }
} finally {
  if (-not $papers.HasExited) { Stop-Process -Id $id -Force }
}
Remove-Item $many

# A document that opens with a password, and what a copy without one says before it asks for a place.
$locked = Join-Path ([IO.Path]::GetTempPath()) 'quorra-behind-a-password.pdf'
New-LockedDocument $locked 'low tide'
$behind = Start-Window "`"$locked`""
$id = $behind.Id
try {
  Step 'a document behind a password' {
    $line = Wait-For $id { $_.Name -eq 'Password' -and $_.Kind -eq 'Edit' } 120
    Verdict ($null -ne $line -and $line.Element.Current.IsPassword) 'a document behind a password asks for it' "the keyboard at $(Get-Focus)"
    $line.Element.SetFocus()
    Type-Keys 'low tide{ENTER}'
    $null = Wait-For $id { $_.Name -eq 'Next Page' -and $_.Kind -eq 'Button' }
    Set-Size $id $wide 760
    Run-Command $id 'copy without a password'
    $says = Get-Text $id 'Anybody can open this copy*'
    $go = Wait-For $id { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq 'PrimaryButton' }
    Verdict ($null -ne $says -and $go.Element.Current.IsEnabled) 'and a copy without one says what that means before it asks for a place' "'$($says.Name)' and '$($go.Name)'"
    Shoot 'without-a-password'
    Type-Keys '{ESC}'
  }
} finally {
  if (-not $behind.HasExited) { Stop-Process -Id $id -Force }
  Remove-Item $locked -ErrorAction SilentlyContinue
}

# A copy with a password, through the system's own dialogue for a file, which is a window of another program.
$open = Join-Path ([IO.Path]::GetTempPath()) 'quorra-to-be-locked.pdf'
$copy = Join-Path ([IO.Path]::GetTempPath()) 'quorra-locked-copy.pdf'
New-Document $open
Remove-Item $copy -ErrorAction SilentlyContinue
$from = Start-Window "`"$open`""
$id = $from.Id
$again = $null
try {
  Step 'a copy with a password is saved' {
    $null = Wait-For $id { $_.Kind -eq 'TabItem' -or $_.Name -like 'Tools: *' } 60
    Run-Command $id 'copy with a password'
    $null = Wait-For $id { $_.Name -eq 'Password' -and $_.Kind -eq 'Edit' }
    Type-Keys 'nineteen herons{TAB}'
    Type-Keys 'nineteen herons'
    Press (Wait-For $id { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq 'PrimaryButton' })
    $asked = Give-Place $copy 'locked-copy-place'
    Verdict $asked.There 'the system asks where the copy goes' "the keyboard at $($asked.Focus)"
    Verdict ($asked.Typed -eq $copy) 'the line for the name takes a whole path' "'$($asked.Typed)'"
    for ($try = 0; $try -lt 40 -and -not ((Test-Path $copy) -and (Get-Item $copy).Length); $try++) { Start-Sleep -Milliseconds 500 }
    $bytes = if (Test-Path $copy) { [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($copy)) } else { '' }
    $says = (Read-Elements $id | Where-Object { $_.Kind -eq 'Text' -and $_.Name -like '*copy*password*' } | ForEach-Object Name) -join ' | '
    Verdict ($bytes -match '/Encrypt' -and -not $bytes.Contains('harbour lights')) 'the copy is there and locked' "$($bytes.Length) bytes, a file: $(Test-Path $copy); the window says '$says'"
    Verdict (-not [IO.File]::ReadAllText($open).Contains('/Encrypt')) 'and the file it was made from is as it was' "$((Get-Item $open).Length) bytes"
    Shoot 'locked-copy-saved'
  }
  if (Test-Path $copy) { Step 'a copy with a password is opened' {
    $script:again = Start-Window "`"$copy`""
    $id = $script:again.Id
    $line = Wait-For $id { $_.Name -eq 'Password' -and $_.Kind -eq 'Edit' } 60
    Verdict ($null -ne $line) 'the copy asks for its password' "the keyboard at $(Get-Focus)"
    $line.Element.SetFocus()
    Type-Keys 'nineteen herons{ENTER}'
    $next = Wait-For $id { $_.Name -eq 'Next Page' -and $_.Kind -eq 'Button' } 30
    $still = Wait-For $id { $_.Name -eq 'Password' -and $_.Kind -eq 'Edit' } 1
    Verdict ($null -ne $next -and $null -eq $still) 'and opens with it' "asked again: $($null -ne $still)"
    Shoot 'locked-copy-opened'
  } }
} finally {
  foreach ($one in $from, $again) { if ($null -ne $one -and -not $one.HasExited) { Stop-Process -Id $one.Id -Force } }
  Remove-Item $open, $copy -ErrorAction SilentlyContinue
}

# Whether a picture is drawn in it. It says nothing to a screen reader, which is told the words beside it.
function Test-Picture($one) {
  $walks = [System.Windows.Automation.TreeWalker]::RawViewWalker
  $left = [System.Collections.Generic.Stack[object]]::new()
  $left.Push($one.Element)
  while ($left.Count -gt 0) {
    $child = $walks.GetFirstChild($left.Pop())
    while ($null -ne $child) {
      if ($child.Current.ClassName -eq 'Image') { return $true }
      $left.Push($child)
      $child = $walks.GetNextSibling($child)
    }
  }
  $false
}

# The last files: the question once, the list, the place one stopped at, and a window without a document, which
# lists them and shows the settings (ADRs 11402 to 11405 and 11442 to 11444). What is kept lies in a folder of this
# function's own. `$Whole` asks for forgetting, a private window and the taskbar's list too, once.
function Show-LastFiles([string]$look, [switch]$Whole) {
  $at = Join-Path ([IO.Path]::GetTempPath()) "quorra-last-files-$look"
  if (Test-Path $at) { Remove-Item $at -Recurse }
  $null = New-Item -ItemType Directory $at
  $first = Join-Path $at 'harbour.pdf'
  $second = Join-Path $at 'lighthouse.pdf'
  New-Document $first -Plain
  New-Document $second -Plain
  $list = Join-Path $at 'quorra\files.txt'
  $pictures = Join-Path $at 'quorra\files.pictures'
  function Measure-Pictures { @(Get-ChildItem $pictures -File -ErrorAction SilentlyContinue).Count }
  $script:began = @()
  # The list as the disk has it, once it says what is wanted, or after twelve seconds.
  function Read-List([string]$wanted) {
    $deadline = (Get-Date).AddSeconds(12)
    do {
      $has = if (Test-Path $list) { (Get-Content $list -Encoding utf8) -join '; ' } else { 'no list' }
      if ($has -like $wanted) { break }
      Start-Sleep -Milliseconds 500
    } while ((Get-Date) -lt $deadline)
    $has
  }
  # Whether the menu of this program's button in the taskbar names a file of this folder.
  function Test-Taskbar([bool]$wanted) {
    $lists = Join-Path $env:APPDATA 'Microsoft\Windows\Recent\CustomDestinations'
    $deadline = (Get-Date).AddSeconds(12)
    do {
      $has = $false
      foreach ($one in Get-ChildItem $lists -File -ErrorAction SilentlyContinue) {
        try { $has = $has -or [Text.Encoding]::Unicode.GetString([IO.File]::ReadAllBytes($one.FullName)).Contains('harbour.pdf') -or
          [Text.Encoding]::Unicode.GetString([IO.File]::ReadAllBytes($one.FullName), 1, $one.Length - 1).Contains('harbour.pdf') } catch { }
      }
      if ($has -eq $wanted) { break }
      Start-Sleep -Milliseconds 500
    } while ((Get-Date) -lt $deadline)
    $has
  }
  $away = { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq 'CloseButton' }
  try {
    Step "the question about the last files in $look" {
      $one = Start-Window "`"$first`"" -At $at
      $script:began += $one
      Wait-Paper $one.Id
      Set-Size $one.Id $wide 760
      $asks = Get-Text $one.Id 'Remember the files you open*'
      Verdict ($null -ne $asks -and -not (Test-Path $list)) 'a new person is asked, and nothing is written before they answer' "'$($asks.Name)'; a list: $(Test-Path $list)"
      Shoot "$look-files-asked"
      Press (Get-Button $one.Id 'Remember')
      $has = Read-List '*harbour.pdf*'
      Verdict ($has -like '*harbour.pdf*') 'after a yes the file is written down' $has
      $deadline = (Get-Date).AddSeconds(20)
      while ((Measure-Pictures) -lt 1 -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
      Verdict ((Measure-Pictures) -eq 1) 'and a small picture of its first page is kept beside it' "$(Measure-Pictures) in $pictures"
      Push-Paper $one.Id
      Run-Command $one.Id 'open recent'
      $row = Wait-For $one.Id { $_.Kind -eq 'ListItem' -and $_.Name -eq 'harbour.pdf' }
      $forget = Get-Button $one.Id 'Forget This File'
      Verdict ($null -ne $row -and $row.Help -like 'Less than an hour ago, in *' -and $null -ne $forget) `
        "Open Recent$dots lists it with when and where, and can forget it" "'$($row.Name)': $($row.Help)"
      Shoot "$look-files-recent"
      Press (Wait-For $one.Id $away)
      Start-Sleep -Milliseconds 700
      Push-Paper $one.Id
      Run-Command $one.Id 'next page'
      Close-Window $one
      Wait-Until-Closed $one
    }
    # Everything after the question hangs on its yes.
    if (-not (Test-Path $list)) {
      Verdict $false "the last files in $look" 'nothing was remembered, so nothing after the question was tried'
      return
    }
    Step "the place one stopped at in $look" {
      $one = Start-Window "`"$first`"" -At $at
      $script:began += $one
      $offer = Get-Text $one.Id 'You were on page 2.' 60
      Shoot "$look-files-stopped"
      Press (Get-Button $one.Id 'Go There')
      Start-Sleep -Seconds 1
      $page = Read-Page $one.Id
      Verdict ($null -ne $offer -and $page.Words -eq '2') 'the place one stopped at is offered, and Go There goes to it' "'$($offer.Name)', then page $($page.Words)"
      Close-Window $one
      Wait-Until-Closed $one
    }
    Step "a window without a document in $look" {
      $one = Start-Window @() -At $at
      $script:began += $one
      $row = Wait-For $one.Id { $_.Kind -eq 'Button' -and $_.Name -eq 'harbour.pdf' } 60
      Set-Size $one.Id $wide 760
      $again = Get-Button $one.Id 'Open What Was Open Last Time'
      $forget = Get-Button $one.Id 'Forget This File: harbour.pdf'
      Verdict ($null -ne $row -and $row.Help -like 'Less than an hour ago, in *' -and $null -ne $again -and $null -ne $forget) `
        'it lists the last files, each with when, where and a button that forgets it' "'$($row.Name)': $($row.Help)"
      (Get-Window $one.Id).Element.SetFocus()
      Start-Sleep -Milliseconds 500
      $focus = Get-Focus
      Verdict ($focus -eq "Button 'Open$dots'") "the keyboard is on Open$dots" $focus
      $deadline = (Get-Date).AddSeconds(12)
      while (-not ($drawn = Test-Picture $row) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
      Verdict $drawn 'the file has the small picture of its first page' "a picture in its row: $drawn"
      Shoot "$look-files-start"
      Send-Keys $one.Id '^,'
      $up = Wait-Dialogue $one.Id 'Settings'
      Open-Page $one.Id 'Comments and Forms'
      $name = Get-Setting $one.Id 'Name on your comments'
      $name.Element.SetFocus()
      (Get-Pattern $name $value).SetValue('Ada')
      Type-Keys '{ENTER}'
      Shoot "$look-files-settings"
      for ($try = 0; $try -lt 10; $try++) {
        $kept = @(Get-ChildItem (Join-Path $at 'quorra') -Filter 'settings*.txt' | ForEach-Object { Get-Content $_.FullName }) -join '; '
        if ($kept -match 'Ada') { break }
        Start-Sleep -Milliseconds 500
      }
      # What stands in the field now tells a change that was lost from one that never came to it.
      $has = Get-Setting $one.Id 'Name on your comments'
      $has = if ($has) { (Get-Pattern $has $value).Current.Value }
      Verdict ($up -and $kept -match 'Ada') "Settings$dots is there without a document, and a change is kept" "the field has '$has', the keyboard at $(Get-Focus); $kept"
      $null = Close-Dialogue $one.Id
      Press (Get-Button $one.Id 'Open What Was Open Last Time')
      $title = Get-Title $one.Id '*harbour.pdf*'
      Verdict ($title -like '*harbour.pdf*') 'what was open the last time opens in this window' "'$title'"
      # Closing the only tab leads back to where one opens the next: the program begins again in a window
      # and a process of its own (ADR 11488).
      Wait-Paper $one.Id
      Push-Paper $one.Id
      $closed = Get-Date
      # A process that has ended no longer says its name.
      $program = $one.ProcessName
      Type-Keys '^w'
      $next = $null
      for ($try = 0; $try -lt 40 -and -not $next; $try++) {
        Start-Sleep -Milliseconds 500
        $next = Get-Process -Name $program -ErrorAction SilentlyContinue |
          Where-Object { $_.Id -ne $one.Id -and $_.StartTime -ge $closed } | Select-Object -First 1
      }
      Wait-Until-Closed $one
      if (-not $next) { throw 'no window came after the last tab was closed' }
      $null = $next.Handle
      $one = $next
      $script:began += $one
      $row = Wait-For $one.Id { $_.Kind -eq 'Button' -and $_.Name -eq 'harbour.pdf' } 60
      $never = Get-Button $one.Id 'Do Not Remember Files'
      Verdict ($null -ne $row -and $null -ne $never) 'closing the last tab leads back to the last files' "'$($row.Name)': $($row.Help); '$($never.Name)'"
      Come-Forward $one.Id
      Shoot "$look-files-back"
      Close-Window $one
      Wait-Until-Closed $one
    }
    if ($Whole) {
      Step "a closed tab in $look" {
        $one = Start-Window "`"$first`"", "`"$second`"" -At $at
        $script:began += $one
        Wait-Paper $one.Id
        $null = Read-List '*lighthouse.pdf*'
        Push-Paper $one.Id
        Run-Command $one.Id 'next document'
        $shown = Get-Title $one.Id '*lighthouse.pdf*'
        Type-Keys '^w'
        $left = Get-Title $one.Id '*harbour.pdf*'
        Type-Keys '^+t'
        $back = Get-Title $one.Id '*lighthouse.pdf*'
        Verdict ($shown -like '*lighthouse*' -and $left -like '*harbour*' -and $back -like '*lighthouse*') `
          'Reopen Closed Tab brings back the tab that was closed' "'$shown', '$left', then '$back'"
        $taskbar = Test-Taskbar $true
        Verdict $taskbar 'the menu of its button in the taskbar names the files' "named: $taskbar"
        Close-Window $one
        Wait-Until-Closed $one
      }
      Step "the last files forgotten in $look" {
        Remove-Item $second
        $one = Start-Window @() -At $at
        $script:began += $one
        $gone = Wait-For $one.Id { $_.Kind -eq 'Button' -and $_.Name -eq 'lighthouse.pdf' } 60
        Verdict ($gone.Help -like 'It is not there any more*' -and -not $gone.Element.Current.IsEnabled) 'a file that is gone says so and opens nothing' "$($gone.Help)"
        Shoot "$look-files-gone"
        Press (Get-Button $one.Id 'Forget This File: lighthouse.pdf')
        $said = Get-Text $one.Id 'lighthouse.pdf is forgotten.'
        $rows = @(Read-Elements $one.Id | Where-Object { $_.Kind -eq 'Button' -and $_.Name -like 'Forget This File: *' } | ForEach-Object Name)
        Verdict ($null -ne $said -and $rows.Count -eq 1) 'one that is forgotten leaves the list, which is said' "'$($said.Name)'; left: $($rows -join ', ')"
        Verdict ((Measure-Pictures) -le 1) 'and its picture went with it' "$(Measure-Pictures) left"
        Press (Get-Button $one.Id 'Forget All Files')
        $said = Get-Text $one.Id 'All files are forgotten.'
        Verdict (-not (Test-Path $pictures)) 'no picture is left after Forget All Files' "there: $(Test-Path $pictures)"
        Verdict ($null -ne $said -and -not (Test-Path $list)) 'Forget All Files takes the list away, file and all' "'$($said.Name)'; a list: $(Test-Path $list)"
        $taskbar = Test-Taskbar $false
        Verdict (-not $taskbar) 'and the taskbar names them no more' "named: $taskbar"
        Close-Window $one
        Wait-Until-Closed $one
      }
      Step "a private window in $look" {
        $one = Start-Window '--private' -At $at
        $script:began += $one
        $says = Get-Text $one.Id 'This is a private window*' 60
        Verdict ($null -ne $says) 'a private window without a document says what it is' "'$($says.Name)'"
        Shoot "$look-files-private"
        Close-Window $one
        Wait-Until-Closed $one
        $one = Start-Window '--private', "`"$first`"" -At $at
        $script:began += $one
        Wait-Paper $one.Id
        $title = Get-Title $one.Id '*private window*'
        Start-Sleep -Seconds 2
        Verdict ($title -like '*private window*' -and -not (Test-Path $list)) 'with one its title says so, and nothing is written down' "'$title'; a list: $(Test-Path $list)"
        Close-Window $one
        Wait-Until-Closed $one
      }
    }
  } finally {
    $script:began | Where-Object { $_ -and -not $_.HasExited } | ForEach-Object { Stop-Process -Id $_.Id -Force }
    $script:began = @()
    Remove-Item $at -Recurse -ErrorAction SilentlyContinue
  }
}

Show-LastFiles 'light' -Whole

# The strip beside the page, the card of a plate and the two commands about it (ADRs 11427, 11471), on a file
# that one person signed and in which the page draws the like of a second signature.
$agreement = Join-Path $PSScriptRoot '..\crates\viewer-core\tests\fixtures\signature_marks\one-signed-one-drawn.pdf'
function Get-Plates([int]$process) {
  @(Read-Elements $process | Where-Object { try { $_.Element.Current.AutomationId -eq 'SignaturePlate' } catch { $false } })
}
function Get-Wide($one) { $one.Element.Current.BoundingRectangle.Width }
function Show-Signatures([string]$look) {
  $about = Start-Window "`"$((Resolve-Path $agreement).Path)`""
  $id = $about.Id
  try {
    Step "the strip of signatures in $look" {
      Wait-Paper $id
      Set-Size $id $wide 760
      Come-Forward $id
      $strip = Get-Over $id 'SignatureStrip' 60
      Start-Sleep -Seconds 1
      $plates = Get-Plates $id
      $named = ($plates | ForEach-Object Name) -join ' | '
      Verdict ($strip.Kind -eq 'Group' -and $strip.Name -eq 'Signatures on this document, and what was changed after them' -and $plates.Count -eq 2) `
        'a strip beside the page has a plate for who signed and one for what only looks signed' "$($strip.Kind) '$($strip.Name)', $named"
      Verdict ($plates[0].Name -like '*Anna Berg*' -and $plates[1].Name -like '*Jonas Vale*is part of the page and no signature.') `
        'each says as a sentence what it is, from the top' $named
      $inside = Test-Inside $id
      Verdict $inside.Whole 'and all of it ends inside the window' $inside.Found
      Shoot "$look-signatures"
      $script:stripWas = Get-Wide $strip
    }
    Step "the card of a signature in $look" {
      Press (Get-Plates $id)[0]
      $card = Get-Over $id 'NoteBox'
      $words = Get-Text $id '*in the name of Anna Berg*'
      Start-Sleep -Milliseconds 500
      $focus = Get-Focus
      Verdict ($null -ne $card -and $null -ne $words) 'a plate that is pressed puts up its card' "'$($card.Name)': '$($words.Name)'"
      Verdict ($focus -eq "Button 'Show What Was Signed'") 'with the keyboard on its first button' "the keyboard at $focus"
      Shoot "$look-signature-card"
      Type-Keys '{ESC}'
      Verdict (Test-Gone $id 'NoteBox') 'and Escape closes it' "the keyboard at $(Get-Focus)"
    }
    Step "the card of a drawn one in $look" {
      Press (Get-Plates $id)[1]
      $words = Get-Text $id 'This is part of the page.*'
      Verdict ($null -ne $words) 'the card of what only looks signed says that it is part of the page' "'$($words.Name)'"
      Type-Keys '{ESC}'
      $null = Test-Gone $id 'NoteBox'
    }
    Step "F6 and the strip in $look" {
      $came = $false
      for ($press = 0; $press -lt 6 -and -not $came; $press++) {
        Type-Keys '{F6}'
        $came = (Get-Focus) -like "Button '*Anna Berg*"
      }
      Verdict $came 'F6 comes to the strip' "the keyboard at $(Get-Focus)"
      Type-Keys '{TAB}'
      $focus = Get-Focus
      Verdict ($focus -like "Button '*Jonas Vale*") 'and Tab goes on to its next plate' "the keyboard at $focus"
    }
    Step "Is This Signed? in $look" {
      Run-Command $id 'is this signed'
      $card = Get-Over $id 'NoteBox'
      $words = Get-Text $id '*Jonas Vale*is part of the page and no signature.*'
      Verdict ($card.Name -eq 'Is This Signed?' -and $null -ne $words) 'Is This Signed? answers in a card' "'$($card.Name)': '$($words.Name)'"
      Shoot "$look-is-this-signed"
      Type-Keys '{ESC}'
      $null = Test-Gone $id 'NoteBox'
    }
    Step "Signature Layer in $look" {
      Run-Command $id 'signature layer'
      $gone = Test-Gone $id 'SignatureStrip'
      $said = Get-Text $id 'The signature layer is off.*'
      Verdict ($gone -and $null -ne $said) 'Signature Layer takes the strip away, and says so' "gone: $gone, '$($said.Name)'"
      Run-Command $id 'signature layer'
      $strip = Get-Over $id 'SignatureStrip'
      $said = Get-Text $id 'The signature layer is on.*'
      Verdict ($null -ne $strip -and $null -ne $said) 'and brings it again, and says that too' "$((Get-Plates $id).Count) plates, '$($said.Name)'"
    }
    Step "the narrow strip in $look" {
      Set-Size $id 800 760
      $strip = Get-Over $id 'SignatureStrip'
      $now = Get-Wide $strip
      $plates = Get-Plates $id
      Verdict ($now -lt $script:stripWas -and $plates.Count -eq 2 -and $plates[0].Name -like '*Anna Berg*') `
        'in a narrow window the strip has shapes alone, and the same sentences' "$now wide, was $($script:stripWas); $(($plates | ForEach-Object Name) -join ' | ')"
      Shoot "$look-signatures-narrow"
    }
  } finally {
    if (-not $about.HasExited) { Stop-Process -Id $id -Force }
  }
}
# What was changed after somebody signed (ADRs 11463, 11464): the same file saved again with 900 where 100 was
# signed. The comparison runs in a program of its own beside the window and comes when it comes.
$changedSince = Join-Path $PSScriptRoot '..\crates\viewer-core\tests\fixtures\signature_marks\signed-then-changed.pdf'
function Show-Changed([string]$look) {
  $about = Start-Window "`"$((Resolve-Path $changedSince).Path)`""
  $id = $about.Id
  $isFlag = { $_.Name -like 'Not as signed. Page 1 is not what Anna Berg signed: the text is different here.*' }
  try {
    Step "the flag of a change in $look" {
      Wait-Paper $id
      Set-Size $id $wide 760
      Come-Forward $id
      $flag = Wait-For $id $isFlag 90
      Start-Sleep -Seconds 1
      $plates = Get-Plates $id
      $named = ($plates | ForEach-Object Name) -join ' | '
      Verdict ($null -ne $flag -and $flag.Kind -eq 'Button' -and $plates.Count -eq 3) `
        'what was changed after signing has a flag beside the page, by itself' $named
      # The flag beside the page says these words too; the line alone begins with "This is".
      $line = Get-Text $id 'This is not what Anna Berg signed*'
      Verdict ($null -ne $line) 'and the line above the page says it' "'$($line.Name)'"
      $inside = Test-Inside $id
      Verdict $inside.Whole 'with all of it inside the window' $inside.Found
      Shoot "$look-changed"
    }
    Step "the card of a change in $look" {
      Press (Wait-For $id $isFlag)
      $words = Get-Text $id '*Signed was:*100*Now:*900*'
      Start-Sleep -Milliseconds 500
      $focus = Get-Focus
      Verdict ($null -ne $words) 'the card of a flag says what was signed and what is there now' "'$($words.Name)'"
      Verdict ($focus -eq "Button 'Show What Was Signed'") 'and offers what was signed, with the keyboard on it' "the keyboard at $focus"
      Shoot "$look-changed-card"
      Type-Keys '{ESC}'
      Verdict (Test-Gone $id 'NoteBox') 'and Escape closes it' "the keyboard at $(Get-Focus)"
    }
    Step "the page as signed, while V is held, in $look" {
      Type-Keys 'd'
      $words = Get-Text $id '*Signed was:*100*Now:*900*'
      Verdict ($null -ne $words) 'D goes to the change and puts its card up' "'$($words.Name)'"
      Type-Keys '{ESC}'
      [void](Test-Gone $id 'NoteBox')
      [Quorra.Hand]::Key(0x56, $true)
      try {
        $then = Get-Text $id 'This is what Anna Berg signed.*'
        Start-Sleep -Seconds 1
        $still = Read-Elements $id | Where-Object { $_.Name -like 'This is not what Anna Berg signed*' } | Select-Object -First 1
        Shoot "$look-changed-as-signed"
      } finally {
        [Quorra.Hand]::Key(0x56, $false)
      }
      $now = Get-Text $id 'This is the document as it is now.'
      $again = Get-Text $id 'This is not what Anna Berg signed*'
      Verdict ($null -eq $still -and $null -ne $again) 'and the line above the page says so meanwhile, and what it said before afterwards' "'$($still.Name)', then '$($again.Name)'"
      Verdict ($null -ne $then -and $null -ne $now) 'V shows what was signed for as long as it is held' "'$($then.Name)', '$($now.Name)'"
      Shoot "$look-changed-as-it-is"
    }
    Step "the keyboard and the flag in $look" {
      $came = $false
      for ($press = 0; $press -lt 6 -and -not $came; $press++) {
        Type-Keys '{F6}'
        $came = (Get-Focus) -like "Button '*Anna Berg*"
      }
      for ($press = 0; $press -lt 3 -and (Get-Focus) -notlike "Button 'Not as signed.*"; $press++) { Type-Keys '{TAB}' }
      $focus = Get-Focus
      Verdict ($came -and $focus -like "Button 'Not as signed.*") 'F6 and Tab come to the flag' "the keyboard at $focus"
    }
  } finally {
    if (-not $about.HasExited) { Stop-Process -Id $id -Force }
  }
}
# What a line above the page asks (ADRs 11487, 11491, 11528, 11529). The issuer's addresses are names that
# nobody has (RFC 6761's .test), so an answer never comes and nothing leaves this machine.
$unasked = Join-Path $PSScriptRoot '..\crates\viewer-core\tests\fixtures\fetched_revocation'
function Show-Asking([string]$look) {
  $trust = Join-Path ([IO.Path]::GetTempPath()) 'quorra-trusted'
  $null = New-Item -ItemType Directory -Force $trust
  Copy-Item (Join-Path $unasked 'root.der') $trust
  $about = Start-Window '--trust-anchors', "`"$trust`"", "`"$((Resolve-Path (Join-Path $unasked 'signed.pdf')).Path)`""
  $id = $about.Id
  try {
    Step "the question to an issuer in $look" {
      Wait-Paper $id
      Set-Size $id $wide 760
      Come-Forward $id
      $ask = Get-Button $id 'Ask Now' 60
      $line = Get-Text $id '*It was not asked whether the certificate of * was withdrawn.'
      Verdict ($null -ne $ask -and $null -ne $line) 'the line on a signature offers to ask the issuer' "'$($line.Name)', '$($ask.Name)'"
      Shoot "$look-issuer-line"
      Press $ask
      $no = Get-Button $id 'Do Not Ask'
      $yes = Get-Button $id 'Ask the Issuer'
      $says = Get-Text $id '*They do not get the document.*'
      Verdict ($null -ne $no -and $null -ne $yes -and $null -ne $says) 'who is asked and what they learn is said first, and each button says what it does' "'$($yes.Name)', '$($no.Name)'"
      Shoot "$look-issuer-asks"
      Press $yes
      $none = Get-Text $id '*could * be reached.' 60
      $again = Get-Button $id 'Try Again'
      Verdict ($null -ne $none -and $null -ne $again) 'a server that is not there is said, with Try Again' "'$($none.Name)', '$($again.Name)'"
      Shoot "$look-issuer-not-reached"
    }
    Step "a line hidden and had back in $look" {
      for ($line = 0; $line -lt 6; $line++) {
        $hide = Read-Elements $id | Where-Object { $_.Kind -eq 'Button' -and $_.Name -eq 'Hide It' } | Select-Object -First 1
        if (-not $hide) { break }
        Press $hide
        Start-Sleep -Milliseconds 700
      }
      $gone = Test-Gone $id 'MessageLine'
      Push-Paper $id
      Run-Command $id 'show hidden notices'
      $back = Get-Text $id '*certificate of * was withdrawn*'
      Verdict ($gone -and $null -ne $back) 'Show Hidden Notices brings a hidden line back' "gone: $gone, then '$($back.Name)'"
      Shoot "$look-notices-back"
    }
  } finally {
    if (-not $about.HasExited) { Stop-Process -Id $id -Force }
    Remove-Item $trust -Recurse -ErrorAction SilentlyContinue
  }
  # An answer another window kept (ADR 11523), put where this program keeps them, under the name it gives
  # them: the end of its time, and a sum over the address. Its README.md says until when it is in force.
  $at = Join-Path ([IO.Path]::GetTempPath()) "quorra-issuers-$look"
  if (Test-Path $at) { Remove-Item $at -Recurse }
  $issuers = Join-Path $at 'quorra\issuers'
  $null = New-Item -ItemType Directory -Force $issuers, $trust
  $answered = Join-Path $PSScriptRoot '..\crates\viewer-core\tests\fixtures\kept_revocation'
  Copy-Item (Join-Path $answered 'root.der') $trust
  $place = [Text.Encoding]::ASCII.GetBytes('http://crl.example.test/root.crl')
  $sum = -join ([Security.Cryptography.SHA256]::Create().ComputeHash($place) | ForEach-Object { $_.ToString('x2') })
  Copy-Item (Join-Path $answered 'crl.der') (Join-Path $issuers "2109806578-$sum.answer")
  $about = Start-Window '--trust-anchors', "`"$trust`"", "`"$((Resolve-Path (Join-Path $answered 'signed.pdf')).Path)`"" -At $at
  $id = $about.Id
  try {
    Step "an issuer's answer that is kept in $look" {
      Wait-Paper $id
      Set-Size $id $wide 760
      Come-Forward $id
      # Before the last files are remembered nothing that was kept is read. The question about them stands behind
      # the line about the signature, so the command says yes. The day is the one the answer in the tree has in it.
      $null = Get-Text $id '*Signer*' 60
      Push-Paper $id
      Run-Command $id 'remember files'
      $line = Get-Text $id "*The issuer's answer is of 1 January 2027." 60
      $ask = Read-Elements $id | Where-Object { $_.Kind -eq 'Button' -and $_.Name -eq 'Ask Now' } | Select-Object -First 1
      Verdict ($null -ne $line -and -not $ask) 'an answer that is in force is used again, and the line says from when it is' "'$($line.Name)', '$($ask.Name)'"
      Shoot "$look-issuer-kept"
      Push-Paper $id
      Run-Command $id 'remember files'
      $left = $true
      for ($wait = 0; $wait -lt 24 -and $left; $wait++) { Start-Sleep -Milliseconds 500; $left = Test-Path $issuers }
      Verdict (-not $left) 'and it goes when no files are to be remembered' "still there: $left"
    }
  } finally {
    if (-not $about.HasExited) { Stop-Process -Id $id -Force }
    Remove-Item $trust, $at -Recurse -ErrorAction SilentlyContinue
  }
  $about = Start-Window "`"$((Resolve-Path $changedSince).Path)`""
  $id = $about.Id
  try {
    Step "the question before printing in $look" {
      Wait-Paper $id
      Set-Size $id 800 760
      Come-Forward $id
      # The comparison says it once the signature was checked; before that a print does not wait.
      $null = Get-Text $id '*not what Anna Berg signed*' 90
      Push-Paper $id
      Type-Keys '^p'
      $asks = Get-Text $id 'Nothing is printed yet: *Anna Berg*'
      $show = Get-Button $id 'Show What Was Signed'
      $print = Get-Button $id 'Print Anyway'
      Verdict ($null -ne $asks -and $null -ne $show -and $null -ne $print) 'a print of what is no longer what was signed waits for a word' "'$($asks.Name)', '$($show.Name)', '$($print.Name)'"
      $inside = Test-Inside $id
      Verdict $inside.Whole 'and in a narrow window all of the question is inside it' $inside.Found
      Shoot "$look-print-asks"
      Press $show
      $title = Get-Title $id '*as Anna Berg signed it*'
      Shoot "$look-print-what-was-signed"
      # What a narrow window's line offers stands behind one button.
      Press (Get-Button $id 'What to Do' 30)
      $offers = Get-Button $id "Print$dots" 30
      $keep = Get-Button $id "Save This Version$dots"
      Verdict ($null -ne $offers -and $null -ne $keep) 'what was signed is shown first, and offers to be printed and saved' "'$title', '$($offers.Name)', '$($keep.Name)'"
      Shoot "$look-print-what-to-do"
    }
  } finally {
    if (-not $about.HasExited) { Stop-Process -Id $id -Force }
  }
  $about = Start-Window "`"$commented`""
  $id = $about.Id
  try {
    Step "from comment to comment in $look" {
      Wait-Paper $id
      Set-Size $id $wide 760
      Come-Forward $id
      Push-Paper $id
      $went = @()
      foreach ($command in 'next comment', 'next comment', 'previous comment') {
        Run-Command $id $command
        Start-Sleep -Seconds 1
        $went += (Get-Marked $id | ForEach-Object Name) -join ', '
      }
      Verdict ($went[0] -like '*word 1' -and $went[1] -like '*word 2' -and $went[2] -like '*word 1') 'Next Comment and Previous Comment go through the list' ($went -join ' | ')
      Shoot "$look-next-comment"
    }
  } finally {
    if (-not $about.HasExited) { Stop-Process -Id $id -Force }
  }
}
Show-Asking 'light'
Show-Signatures 'light'
Show-Changed 'light'

# Places marked to be blacked out, what is said of them, and the removal into a new file, which is then opened
# and looked through for the word that went (ADRs 11410 to 11412, 11449 to 11452 and 11495).
function Test-No-Text([int]$process, [string]$called) {
  for ($look = 0; $look -lt 20; $look++) {
    if ($null -eq (Get-Text $process $called 0)) { return $true }
    Start-Sleep -Milliseconds 300
  }
  $false
}
function Show-BlackOut([string]$look) {
  $letter = Join-Path ([IO.Path]::GetTempPath()) 'quorra-letter.pdf'
  $away = Join-Path ([IO.Path]::GetTempPath()) 'quorra-to-give-away.pdf'
  New-Document $letter
  Remove-Item $away -ErrorAction SilentlyContinue
  $was = [IO.File]::ReadAllBytes($letter)
  $marks = '1 place is marked. Nothing is removed yet.'
  $from = Start-Window "`"$letter`""
  $id = $from.Id
  try {
    Step "a place marked from the bar in $look" {
      Wait-Paper $id
      Set-Size $id $wide 760
      Come-Forward $id
      Push $id 600 40
      Type-Keys '^a'
      Press (Get-Line (Read-Under $id 'For the marked words') "Black Out$dots")
      $says = Get-Text $id $marks
      $takes = Get-Button $id "Take Them Out$dots"
      Verdict ($null -ne $says -and $null -ne $takes) 'Black Out at marked words marks them, and a line says that nothing is removed yet' "'$($says.Name)' and '$($takes.Name)'"
      Shoot "$look-black-out-marked"
      Come-Forward $id
      Type-Keys '^z'
      Verdict (Test-No-Text $id $marks) 'Ctrl+Z takes the mark back and the line with it' "the keyboard at $(Get-Focus)"
    }
    Step "a place marked with the mouse in $look" {
      Push $id 600 40
      Run-Command $id "black out$dots"
      $says = Get-Text $id 'Drag over words*'
      $start = Get-Spot $id 62 248
      $end = Get-Spot $id 200 248
      [Quorra.Hand]::Drag($start.X, $start.Y, $end.X, $end.Y)
      $marked = Get-Text $id $marks
      Verdict ($null -ne $says -and $null -ne $marked) 'with the tool in the hand words that are dragged over are marked' "'$($says.Name)', then '$($marked.Name)'"
      Shoot "$look-black-out-mouse"
      Type-Keys '{ESC}{ESC}'
      Run-Command $id 'discard the marks'
      Verdict (Test-No-Text $id $marks) 'and Discard the Marks takes them back' "the keyboard at $(Get-Focus)"
    }
    Step "every place of a word in $look" {
      Push $id 600 40
      Type-Keys '^f'
      Type-Keys 'harbour'
      Run-Command $id 'black out every place'
      $says = Get-Text $id '"harbour" stands in 1 place on 1 page.'
      $mark = Get-Button $id 'Mark It'
      Verdict ($null -ne $says -and $null -ne $mark) 'every place of a word is counted before one is marked' "'$($says.Name)' and '$($mark.Name)'"
      Shoot "$look-black-out-everywhere"
      Press $mark
      $marked = Get-Text $id $marks
      Verdict ($null -ne $marked) 'and marked after a yes' "'$($marked.Name)'"
      (Wait-For $id { $_.Name -eq 'Find in document' -and $_.Kind -eq 'Edit' }).Element.SetFocus()
      Type-Keys '{ESC}'
    }
    Step "closing with a mark in $look" {
      Close-Window $from
      $asks = Get-Text $id '*places are marked to be blacked out and nothing is removed yet*'
      $named = @(Get-Button $id 'Close Without Saving'; Get-Button $id 'Keep Open')
      Verdict ($named.Count -eq 2 -and $asks.Name -clike 'Places are marked*') 'and names what each button does' (($named | ForEach-Object Name) -join ' and ')
      Shoot "$look-black-out-closing"
      $stays = Close-Dialogue $id
      Verdict ($null -ne $asks -and $stays -and -not $from.HasExited) 'closing a window with a mark in it asks first, and Keep Open leaves it open' "'$($asks.Name)'"
    }
    Step "what is said before the removal in $look" {
      Come-Forward $id
      Press (Get-Button $id "Take Them Out$dots")
      $says = Get-Text $id '1 place is marked: 1 on page 1.*'
      $go = Wait-For $id { $_.Kind -eq 'Button' -and $_.Element.Current.AutomationId -eq 'PrimaryButton' -and $_.Element.Current.IsEnabled } 30
      # The new file is made and its pages compared while the dialogue stands, and its first line tells how far that is.
      $deadline = (Get-Date).AddSeconds(30)
      do { $focus = Get-Focus; Start-Sleep -Milliseconds 200 }
      while ($focus -notlike "Text '*look* different*'" -and (Get-Date) -lt $deadline)
      Verdict ($says.Name -like '*What stands there is removed and not only covered*' -and $null -ne $go) `
        'the button says how many places on which pages, what goes and what stays' "'$($says.Name)' and '$($go.Name)'"
      # What was found is there to be looked at before anything is kept, so the keyboard begins at it (ADR 11811).
      Verdict ($focus -like "Text '*look* different*'") 'the keyboard is on what there is to look at' "the keyboard at $($focus.Substring(0, [Math]::Min(60, $focus.Length)))"
      Shoot "$look-black-out-asks"
      Type-Keys '{ENTER}'
      $asked = Give-Place $away "$look-black-out-place"
      Verdict ($asked.Proposed -like 'quorra-letter.blacked-out*' -and $asked.Typed -eq $away) 'Enter goes on to the place, under a name of its own' "'$($asked.Proposed)', then '$($asked.Typed)'"
    }
    Step "what is said after the removal in $look" {
      $says = Get-Text $id '1 place on 1 page taken out*' 40
      Verdict ($says.Name -eq '1 place on 1 page taken out, and its words are nowhere else in the new file.') 'a line says what went and that it is nowhere else' "'$($says.Name)'"
      $still = [Convert]::ToBase64String([IO.File]::ReadAllBytes($letter)) -eq [Convert]::ToBase64String($was)
      Verdict $still 'the file it was made from is as it was' "$($was.Length) bytes"
      $bytes = if (Test-Path $away) { [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($away)) } else { '' }
      Verdict ($bytes.StartsWith('%PDF-') -and -not $bytes.Contains('harbour')) 'and the new one has no such word in its bytes' "$($bytes.Length) bytes"
      Shoot "$look-black-out-done"
      Press (Get-Button $id 'What Was Taken Out')
      $went = Get-Text $id '*Page 1, 1 place: 7 letters.*'
      Verdict ($null -ne $went) 'What Was Taken Out has it page by page' "'$($went.Name)'"
      Shoot "$look-black-out-details"
      Type-Keys '{ESC}'
    }
    Step "the new file in $look" {
      Come-Forward $id
      $came = $false
      for ($press = 0; $press -lt 8 -and -not $came; $press++) {
        Type-Keys '{F6}'
        $came = (Get-Focus) -in "Button 'What Was Taken Out'", "Button 'What to Do'"
      }
      Verdict $came 'F6 comes to the line and its first button' "the keyboard at $(Get-Focus)"
      Press (Get-Offer $id 'Open')
      $title = Get-Title $id '*quorra-to-give-away.pdf*page*'
      Verdict ($title -like '*quorra-to-give-away.pdf*page*') 'which opens the new file beside the first' "'$title'"
      Push $id 600 40
      Shoot "$look-black-out-new-file"
      Set-Clipboard -Value 'nothing of the page'
      Type-Keys '^a'
      Type-Keys '^c'
      $words = ((Get-Clipboard) -join ' ').Trim()
      Verdict ($words -like '*lights over the water' -and $words -notlike '*harbour*') 'its words are those that were not marked' "'$words'"
      Type-Keys '^f'
      $field = Wait-For $id { $_.Name -eq 'Find in document' -and $_.Kind -eq 'Edit' }
      (Get-Pattern $field $value).SetValue('harbour')
      Press (Wait-For $id { $_.Name -eq 'Next' -and $_.Kind -eq 'Button' })
      $nowhere = Wait-For $id { $_.Name -eq 'Not in this document' }
      Verdict ($null -ne $nowhere) 'and a search in it for the word that went finds nothing' "'$($nowhere.Name)'"
    }
  } finally {
    if (-not $from.HasExited) { Stop-Process -Id $id -Force }
    Remove-Item $letter, $away -ErrorAction SilentlyContinue
  }
}
Show-BlackOut 'light'

# The words in the find bar (ADR 11513): how many places hold them, the two switches, and the list of all of
# them by the mouse and by the keyboard. Its document has the word twice on page 1, once with a capital and an
# s, never on page 2 and once on page 3.
$harbours = Join-Path ([IO.Path]::GetTempPath()) 'quorra-finds.pdf'
$said = @('the harbour and two Harbours', 'nothing of it', 'back to the harbour') |
  ForEach-Object { "BT /F0 24 Tf 60 240 Td ($_) Tj ET" }
Write-Objects $harbours (@(
    '<< /Type /Catalog /Pages 2 0 R >>'
    '<< /Type /Pages /Kids [4 0 R 5 0 R 6 0 R] /Count 3 >>'
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>') +
  @(7..9 | ForEach-Object { "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Contents $_ 0 R /Resources << /Font << /F0 3 0 R >> >> >>" }) +
  @($said | ForEach-Object { "<< /Length $($_.Length) >>`nstream`n$_`nendstream" }))

# What the text with this id says, once it says what is wanted.
function Wait-Said([int]$process, [string]$which, [string]$wanted, [int]$seconds = 12) {
  $has = Wait-For $process { try { $_.Element.Current.AutomationId -eq $which -and $_.Name -eq $wanted } catch { $false } } $seconds
  if ($has) { return $has.Name }
  $other = Read-Elements $process | Where-Object { try { $_.Element.Current.AutomationId -eq $which } catch { $false } } | Select-Object -First 1
  "not that, but '$($other.Name)'"
}
function Switch-Over([int]$process, [string]$which) {
  $switch = Get-Over $process $which
  (Get-Pattern $switch ([System.Windows.Automation.TogglePattern])).Toggle()
  $switch
}
function Show-Finds([string]$look) {
  $papers = Start-Window "`"$harbours`""
  $id = $papers.Id
  try {
    Step "the find bar and its two switches in $look" {
      Wait-Paper $id
      Set-Size $id $wide 760
      Come-Forward $id
      Type-Keys '^f'
      Type-Keys 'harbour'
      $all = Wait-Said $id 'FindStanding' '3 found'
      Verdict ($all -eq '3 found') 'the bar says how many places the document has while the word is typed' "'$all'"
      Type-Keys '{ENTER}'
      $first = Wait-Said $id 'FindStanding' '1 of 3'
      Verdict ($first -eq '1 of 3') 'and which of them one is at' "'$first'"
      $whole = Switch-Over $id 'FindWholeWords'
      $two = Wait-Said $id 'FindStanding' '1 of 2'
      Verdict ($two -eq '1 of 2' -and $whole.Name -eq 'Whole words' -and $whole.Help) 'Whole words leaves out the longer one, and says what it does' "'$two', $($whole.Name): $($whole.Help)"
      $null = Switch-Over $id 'FindWholeWords'
      $capitals = Switch-Over $id 'FindSameCapitals'
      $same = Wait-Said $id 'FindStanding' '1 of 2'
      Verdict ($same -eq '1 of 2' -and $capitals.Name -eq 'Same capitals' -and $capitals.Help) 'and Same capitals the one with a capital' "'$same', $($capitals.Name): $($capitals.Help)"
      $null = Switch-Over $id 'FindSameCapitals'
      $null = Wait-Said $id 'FindStanding' '1 of 3'
      Come-Forward $id
      Shoot "$look-find-bar"
    }
    Step "the find bar in a narrow window in $look" {
      Set-Size $id 560 700
      $bar = 'FindPrevious', 'FindNext', 'FindWholeWords', 'FindSameCapitals', 'FindList', 'FindClose', 'FindStanding'
      $edge = (Get-Window $id).Element.Current.BoundingRectangle.Right
      $past = @($bar | Where-Object {
          $one = Get-Over $id $_
          $null -eq $one -or $one.Element.Current.IsOffscreen -or $one.Element.Current.BoundingRectangle.Right -gt $edge })
      Verdict ($past.Count -eq 0) 'all of the bar is inside a narrow window' "a window to $edge; past it: $($past -join ', ')"
      Come-Forward $id
      Shoot "$look-find-bar-narrow"
      Set-Size $id $wide 760
    }
    Step "the list of finds in $look" {
      Press (Get-Over $id 'FindList')
      $status = Wait-Said $id 'FindStatus' '3 places on 2 pages'
      $rows = @(Read-Elements $id | Where-Object { $_.Kind -eq 'ListItem' -and $_.Name -like 'Page *' })
      $names = ($rows | ForEach-Object Name) -join ' | '
      Verdict ($status -eq '3 places on 2 pages' -and $rows.Count -eq 5 -and $rows[0].Name -eq 'Page 1' -and $rows[2].Name -like '*and two Harbours*') `
        'List shows every place under the name of its page, with the words around it' "'$status': $names"
      $focus = Get-Focus
      Verdict ($focus -like "ListItem '*the harbour and two*'") 'with the keyboard on the find one is at' "the keyboard at $focus"
      Come-Forward $id
      Shoot "$look-finds"
    }
    Step "the finds by the keyboard in $look" {
      Click-On (Get-Change $id '*the harbour and two*')
      Type-Keys '{DOWN}'
      Type-Keys '{DOWN}'
      $focus = Get-Focus
      $page = (Read-Page $id).Words
      $third = Wait-Said $id 'FindStanding' '3 of 3'
      Verdict ($focus -like "ListItem '*back to the harbour*'" -and $page -eq '3' -and $third -eq '3 of 3') 'the arrows pass over the name of a page, and the page and the number go along' "the keyboard at $focus, page '$page', '$third'"
      Come-Forward $id
      Shoot "$look-finds-third"
      Type-Keys '{HOME}'
      $focus = Get-Focus
      Verdict ($focus -like "ListItem '*the harbour and two*'") 'Home goes to the first' "the keyboard at $focus"
      Type-Keys '{ENTER}'
      $focus = Get-Focus
      Verdict ($focus -notlike 'ListItem*') 'and Enter gives the page the keyboard' "the keyboard at $focus"
    }
    Step "the finds by the mouse in $look" {
      Click-On (Get-Change $id '*back to the harbour*')
      $page = (Read-Page $id).Words
      $third = Wait-Said $id 'FindStanding' '3 of 3'
      Verdict ($page -eq '3' -and $third -eq '3 of 3') 'a click on a find goes to its page' "page '$page', '$third'"
      Type-Keys '{ESC}'
      $focus = Get-Focus
      Verdict ($focus -eq "Edit 'Find in document'") 'Escape goes from the list to the words' "the keyboard at $focus"
    }
  } finally {
    if (-not $papers.HasExited) { Stop-Process -Id $id -Force }
  }
}
Show-Finds 'light'

# What an organisation fixes on this machine (ADR 11537): its values stand in the registry only while this looks, and
# a machine that has some of its own is left alone.
$policy = 'HKLM:\SOFTWARE\Policies\Quorra'
function Show-Rules([string]$look) {
  if (Test-Path $policy) { Verdict $false "an organisation's rules in $look" 'this machine has some, so none were tried'; return }
  # The window as the last line has to find it, whatever stopped the lines that started it.
  $script:ruled = $null
  try {
    Step "an organisation's rules in $look" {
      $null = New-Item $policy -Force
      foreach ($line in @(
          @('fixed links', 'refuse'), @('reason links', 'Ask the desk.'), @('page-layout', 'sideways'),
          @('fixed restrictions.print', 'on'))) {
        $null = New-ItemProperty $policy -Name $line[0] -Value $line[1] -PropertyType String
      }
      $one = Start-Window "`"$things`""
      $script:ruled = $one
      Wait-Paper $one.Id
      Set-Size $one.Id $wide 760
      Come-Forward $one.Id
      $says = Wait-For $one.Id { $_.Name -like "*in your organisation's settings*page-layout*" }
      Verdict ($null -ne $says) 'a value that says nothing is named, and the window opens all the same' "'$($says.Name)'"
      Shoot "$look-rules-said"
      Push-Paper $one.Id
      Type-Keys '^,'
      $null = Wait-Dialogue $one.Id 'Settings'
      Open-Page $one.Id 'What a Document May Do'
      $links = Get-Setting $one.Id 'Following links to the web'
      $field = Get-Pattern $links $value
      $why = Get-Text $one.Id 'Set by your organisation: Ask the desk.'
      Verdict ($links.Kind -eq 'Edit' -and $field.Current.IsReadOnly -and $field.Current.Value -eq 'Refuse') `
        'what the organisation fixed is shown and cannot be changed' "$($links.Kind) '$($field.Current.Value)', to be read only: $($field.Current.IsReadOnly)"
      Verdict ($null -ne $why -and $links.Help -like 'Set by your organisation: Ask the desk.*') `
        'who fixed it and why stands beneath the row, and is heard with it' "'$($why.Name)'; the row says '$($links.Help)'"
      $printing = Get-Setting $one.Id 'Printing'
      Verdict ($printing.Kind -eq 'ComboBox') "a document's own restriction stays the reader's to set" "$($printing.Kind) '$($printing.Name)'"
      $links.Element.SetFocus()
      Start-Sleep -Milliseconds 700
      # On the screen, between its value and what comes next, which stands under the rows and is always there.
      $next = Get-Button $one.Id 'As Delivered'
      $of = $links.Element.Current.BoundingRectangle
      $said = $why.Element.Current.BoundingRectangle
      $foot = $next.Element.Current.BoundingRectangle
      Verdict (-not $why.Element.Current.IsOffscreen -and -not $said.IsEmpty -and $said.Height -gt 8 -and
        $said.Top -ge $of.Bottom - 2 -and $said.Bottom -le $foot.Top + 1) `
        'with the keyboard on the row the sentence is in sight, between its value and what comes next' `
        "the value to $($of.Bottom), the sentence from $($said.Top) to $($said.Bottom), As Delivered from $($foot.Top), out of sight: $($why.Element.Current.IsOffscreen)"
      Shoot "$look-rules"
      $null = Close-Dialogue $one.Id
      Close-Window $one
      Wait-Until-Closed $one
    }
  } finally {
    Remove-Item $policy -Recurse -ErrorAction SilentlyContinue
    if ($script:ruled -and -not $script:ruled.HasExited) { Stop-Process -Id $script:ruled.Id -Force }
  }
}
Show-Rules 'light'

# The looks a person can choose in Windows: photographs of the ribbon, its letters, the list, two menus
# under the pointer and the row in each, and one line, since a look is judged by looking.
function Show-Look([string]$look) {
  $papers = Start-Window "`"$things`""
  $id = $papers.Id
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
    Step "the side panel in $look" {
      Push $id 600 40
      Type-Keys '{F4}'
      (Get-Pattern (Wait-For $id { $_.Name -eq 'Panel' -and $_.Kind -eq 'ComboBox' }) $expand).Expand()
      Shoot "$look-panel"
      Type-Keys '{ESC}{F4}'
    }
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
      # A name of two words stands in two lines, "Wavy Underline", and makes its whole row 61 high: a picture of
      # 20 and lines of 16 with their edges. A word broken in two would be a third line, 77. Large text has no
      # room for any words there, and two lines of it would be higher than 60.
      $most = if ($look -eq 'large-text') { 60 } else { 70 }
      $high = @((Read-Under $id 'For the marked words').Lines | Where-Object Name -in 'Copy', 'Highlight', 'Underline' |
          ForEach-Object { $_.Element.Current.BoundingRectangle.Height })
      Verdict ($high.Count -eq 3 -and -not ($high | Where-Object { $_ -gt $most })) `
        "no word beneath a small picture is broken in $look" "the buttons are $($high -join ', ') high"
      Shoot "$look-menu-words"
      Type-Keys '{ESC}'
    }
    Step "a save and What I Changed in $look" {
      Fill $id 'Ada'
      Type-Keys '^s'
      $null = Get-Button $id 'Into This File'
      Shoot "$look-save-asks"
      Run-Command $id 'what i changed'
      $edge = Measure-StepPicture (Get-Change $id '*Ada*')
      Verdict ($edge -ge 150) "a small picture stands beside a line in $look" "$edge pixels of the line round it"
      Shoot "$look-what-i-changed"
      Push $id 600 40
      Type-Keys '{F4}'
    }
    Step "the row in $look" {
      Press (Wait-For $id { $_.Name -eq 'Small in One Row' -and $_.Kind -eq 'Button' })
      $null = Wait-For $id { $_.Name -eq 'File' -and $_.Kind -eq 'MenuItem' }
      $task = Wait-For $id { $_.Name -eq 'Task' -and $_.Kind -eq 'ComboBox' }
      (Get-Pattern $task $expand).Expand()
      (Get-Pattern (Wait-For $id { $_.Name -eq 'Comment' -and $_.Kind -eq 'ListItem' }) $selection).Select()
      (Get-Pattern $task $expand).Collapse()
    }
    Shoot "$look-row"
  } finally {
    if (-not $papers.HasExited) { Stop-Process -Id $id -Force }
  }
  Show-Papers $look
  Show-People $look
  Show-Smaller $look
  Show-Archive $look
  Show-Errands $look
  Show-Comments $look
  Show-LastFiles $look
  Show-Signatures $look
  Show-Changed $look
  Show-Asking $look
  Show-BlackOut $look
  Show-Finds $look
  Show-Rules $look
  Show-Pages $look
  Show-FileField $look
  Show-Printing $look
}

# Three pages of 700 by 300 points: on the first a field for a file, which Table 231's bit 21 makes it, and on the
# second a line of words. The next three ask about it.
$filed = Join-Path ([IO.Path]::GetTempPath()) 'quorra-filed.pdf'
$objects = @(
  '<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [7 0 R] /DA (/F0 12 Tf 0 g) /DR << /Font << /F0 6 0 R >> >> >> >>'
  '<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>'
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Resources << >> /Annots [7 0 R] >>'
  "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Contents 8 0 R /Resources << /Font << /F0 6 0 R >> >> >>"
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Resources << >> >>'
  '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>'
  '<< /Type /Annot /Subtype /Widget /FT /Tx /Ff 1048576 /T (name) /F 4 /Rect [60 80 260 110] /P 3 0 R >>'
  "<< /Length 50 >>`nstream`nBT /F0 24 Tf 60 240 Td (harbour lights) Tj ET     `nendstream")
Write-Objects $filed $objects

# The pages chosen in their list (ADR 11755): by the pointer and by the keyboard, what is said of them, and the
# commands of their own menu.
function Get-Pages([int]$process) { @(Read-Elements $process | Where-Object { $_.Kind -eq 'ListItem' -and $_.Name -match '^Page \d+$' }) }
function Get-ChosenPages([int]$process) { (Get-Pages $process | Where-Object { Test-Chosen $_ } | ForEach-Object { $_.Name -replace 'Page ' }) -join ' ' }
function Wait-PagesSay([int]$process, [string]$wanted) {
  $deadline = (Get-Date).AddSeconds(10)
  do {
    $said = (Get-Over $process 'PagesSay' 0).Name
    if ($said -eq $wanted) { break }
    Start-Sleep -Milliseconds 400
  } while ((Get-Date) -lt $deadline)
  $said
}
function Show-Pages([string]$look) {
  $held = Start-Window "`"$filed`""
  $id = $held.Id
  try {
    $null = Get-Spot $id 0 0
    Set-Size $id $wide 760
    Step "the pages chosen with the pointer in $look" {
      # The other word for Every Page, which no other command has.
      Run-Command $id 'select all pages'
      $rows = Get-Pages $id
      $focus = Get-Focus
      Verdict ($rows.Count -eq 3 -and $focus -like "ListItem 'Page 1*") 'Choose Pages shows the pages and gives their list the keyboard' "$($rows.Count) pages, the keyboard at $focus"
      Click-On ($rows | Where-Object Name -eq 'Page 2')
      [Quorra.Hand]::Key(0x11, $true)
      try { Click-On (Get-Pages $id | Where-Object Name -eq 'Page 3') } finally { [Quorra.Hand]::Key(0x11, $false) }
      $said = Wait-PagesSay $id '2 of 3 pages chosen'
      Verdict ((Get-ChosenPages $id) -eq '2 3' -and $said -eq '2 of 3 pages chosen') 'a click chooses a page and Ctrl adds one, which is said under the list' "pages $(Get-ChosenPages $id), '$said'"
      Shoot "$look-pages-chosen"
      Click-On (Get-Pages $id | Where-Object Name -eq 'Page 1')
      [Quorra.Hand]::Key(0x10, $true)
      try { Click-On (Get-Pages $id | Where-Object Name -eq 'Page 2') } finally { [Quorra.Hand]::Key(0x10, $false) }
      Verdict ((Get-ChosenPages $id) -eq '1 2') 'and Shift chooses those between' "pages $(Get-ChosenPages $id)"
    }
    Step "the pages chosen with the keyboard in $look" {
      Type-Keys '^a'
      Verdict ((Get-ChosenPages $id) -eq '1 2 3') 'Ctrl+A chooses every page' "pages $(Get-ChosenPages $id)"
      Type-Keys '{HOME}'
      Type-Keys '+{DOWN}'
      Verdict ((Get-ChosenPages $id) -eq '1 2') 'an arrow moves, and with Shift it chooses' "pages $(Get-ChosenPages $id), the keyboard at $(Get-Focus)"
      Type-Keys '+{F10}'
      $menu = Read-Under $id 'For the chosen pages'
      Verdict (Test-Lines $menu @('Rotate Pages Quarter Right (2 Pages)', 'Move 2 Pages Down', 'Duplicate 2 Pages', 'Delete 2 Pages', 'Choose Pages Every Page')) 'their menu says what it does, and to how many' $menu.Found
      Shoot "$look-pages-menu"
      Press (Get-Line $menu 'Delete 2 Pages')
      $title = Get-Title $id '*page 1 of 1*'
      Verdict ($title -like '*page 1 of 1*' -and (Get-Pages $id).Count -eq 1) 'two are taken out of the document' "'$title', $((Get-Pages $id).Count) page(s) in the list"
      Type-Keys '^z'
      $title = Get-Title $id '*of 3*'
      Verdict ($title -like '*of 3*' -and (Get-Pages $id).Count -eq 3) 'and Ctrl+Z brings them back' "'$title', $((Get-Pages $id).Count) page(s), the keyboard at $(Get-Focus)"
    }
    Step "the pages in a narrow window in $look" {
      Set-Size $id 500 620
      Run-Command $id 'odd pages'
      Type-Keys '^a'
      $said = Wait-PagesSay $id '3 of 3 pages chosen'
      $line = (Get-Over $id 'PagesSay').Element.Current.BoundingRectangle
      $own = (Get-Window $id).Element.Current.BoundingRectangle
      Verdict ($said -eq '3 of 3 pages chosen' -and $line.Right -le $own.Right -and $line.Bottom -le $own.Bottom) 'the line under the list is whole in a narrow window' "'$said' at $line in $own"
      $does = Get-Button $id 'What to Do'
      $over = (Get-Over $id 'MessageLine').Element.Current.BoundingRectangle
      $at = $does.Element.Current.BoundingRectangle
      $cut = @(Get-CutButtons $id $look 'What to Do')
      Verdict ($cut.Count -eq 0 -and $at.Left -ge $over.Left - 1 -and $at.Right -le $over.Right + 1 -and $at.Bottom -le $over.Bottom + 1) `
        'and so is the button of the line above the page' "$($cut -join '; ') the button at $at, the line at $over"
      Shoot "$look-pages-narrow"
    }
  } finally { if (-not $held.HasExited) { Stop-Process -Id $id -Force } }
}

# The button in a field that asks for a file (ADR 11756).
function Show-FileField([string]$look) {
  $given = Join-Path ([IO.Path]::GetTempPath()) 'quorra-given.txt'
  [IO.File]::WriteAllText($given, 'what is submitted')
  $held = Start-Window "`"$filed`""
  $id = $held.Id
  try {
    Step "a field for a file in $look" {
      $field = Wait-For $id { $_.Name -eq 'name' -and $_.Kind -eq 'Edit' } 60
      Set-Size $id $wide 760
      $choose = Get-Over $id 'FieldChooseFile'
      # The page tells of the field at its whole rectangle, and the box that is typed into stands over it.
      $whole = $field.Element.Current.BoundingRectangle
      $room = (Wait-For $id { $_.Name -eq 'name' -and $_.Element.Current.ClassName -eq 'TextBox' }).Element.Current.BoundingRectangle
      $at = $choose.Element.Current.BoundingRectangle
      Verdict ($choose.Name -eq 'Choose a file for name' -and [Math]::Abs($at.Left - $room.Right) -le 2 -and [Math]::Abs($at.Right - $whole.Right) -le 2 -and [Math]::Abs($at.Height - $room.Height) -le 2) `
        'the button stands in the field, after its text' "'$($choose.Name)' at $at, the text at $room, the field at $whole"
      (Wait-For $id { $_.Name -eq 'name' -and $_.Kind -eq 'Edit' }).Element.SetFocus()
      Type-Keys '{TAB}'
      $focus = Get-Focus
      Verdict ($focus -eq "Button 'Choose a file for name'") 'Tab goes from the text to it' "the keyboard at $focus"
      Shoot "$look-file-field"
      if ($look -eq 'light') {
        Type-Keys ' '
        $asked = Give-Place $given 'file-field-chooser'
        $has = Read-Field $id $given
        Verdict ($asked.There -and $has -eq $given) 'it opens the system''s chooser, and the file chosen is in the field' "'$has', typed '$($asked.Typed)'"
        # Past the field the keyboard is gone from it, and what is seen is the end of the path (ADR 11801).
        Type-Keys '{TAB}{TAB}'
        Start-Sleep -Milliseconds 700
        $box = Wait-For $id { $_.Name -eq 'name' -and $_.Element.Current.ClassName -eq 'TextBox' }
        $room = $box.Element.Current.BoundingRectangle
        $named = (Get-Pattern $box ([System.Windows.Automation.TextPattern])).DocumentRange.FindText('quorra-given.txt', $true, $false)
        $seen = @(if ($named) { $named.GetBoundingRectangles() })
        Verdict ($seen.Count -gt 0 -and $seen[0].Width -gt 20 -and $seen[0].Left -ge $room.Left -and $seen[0].Right -le $room.Right + 1) `
          'and the name of the file is what is seen of its path' "the name at $($seen -join ' '), the field at $room"
        Shoot 'file-field-chosen'
      }
    }
  } finally {
    if (-not $held.HasExited) { Stop-Process -Id $id -Force }
    Remove-Item $given -ErrorAction SilentlyContinue
  }
}

# Print… (ADRs 11757 to 11759): the dialogue in every look, and once two pages sent to a printer that writes a PDF
# beside this script's other files, which is then opened; and a printer that went away meanwhile.
function Get-Radio([int]$process, [string]$called) { Wait-For $process { $_.Kind -eq 'RadioButton' -and $_.Name -like $called } }
function Show-Printing([string]$look, [switch]$Whole) {
  $driver = Get-PrinterDriver -ErrorAction SilentlyContinue | Where-Object { $_.Name -like 'Microsoft Print To PDF' } | Select-Object -First 1
  $printed = Join-Path ([IO.Path]::GetTempPath()) "quorra-printed-$look.pdf"
  $printer = 'Quorra check'
  Remove-Item $printed -ErrorAction SilentlyContinue
  if ($driver) {
    Add-PrinterPort -Name $printed
    Add-Printer -Name $printer -DriverName $driver.Name -PortName $printed
  }
  $held = Start-Window "`"$filed`""
  $id = $held.Id
  try {
    Step "the print dialogue in $look" {
      $null = Get-Spot $id 0 0
      Set-Size $id 500 620
      Run-Command $id 'print…'
      $list = Get-Over $id 'PrintPrinter' 20
      $null = Wait-For $id { $_.Name -eq 'Print' -and $_.Kind -eq 'Button' -and $_.Element.Current.IsEnabled } 20
      $focus = Get-Focus
      Verdict ($list.Name -eq 'Printer' -and $list.Element.Current.IsEnabled -and $focus -like "ComboBox 'Printer'*") 'the printers are there, and the keyboard is on them' "'$($list.Name)', the keyboard at $focus"
      $parts = @('PrintCopies', 'PrintSides' | ForEach-Object { (Get-Over $id $_).Name }) + (Get-Radio $id 'All 3 pages').Name
      Verdict (($parts -join '|') -eq 'Copies|Sides|All 3 pages') 'the pages, the copies and the sides have names' ($parts -join ', ')
      $cut = @(Get-CutButtons $id $look)
      $inside = Test-Inside $id
      Verdict ($cut.Count -eq 0 -and $inside.Whole) 'and all of it is whole in a narrow window' "$($cut -join '; '); $($inside.Found)"
      Shoot "$look-print"
      $scale = Get-Over $id 'PrintScale'
      $first = @((Get-Pattern $scale ([System.Windows.Automation.SelectionPattern])).Current.GetSelection() | ForEach-Object { $_.Current.Name }) -join ', '
      (Get-Pattern $scale $expand).Expand()
      $sizes = @(Read-Elements $id | Where-Object { $_.Kind -eq 'ListItem' -and $_.Name -in 'Actual size', 'Shrink to fit', 'Fit to page' } | ForEach-Object Name | Select-Object -Unique)
      (Get-Pattern $scale $expand).Collapse()
      Verdict ($scale.Name -eq 'Size on the paper' -and $first -eq 'Shrink to fit' -and $sizes.Count -eq 3) 'the size on the paper is chosen from three, as in the other windows' "'$($scale.Name)' on '$first' of $($sizes -join ', ')"
      (Get-Pattern (Get-Radio $id 'Some pages') $selection).Select()
      $line = Get-Over $id 'PrintPages'
      (Get-Pattern $line $value).SetValue('4')
      Start-Sleep -Milliseconds 700
      $said = (Get-Over $id 'PrintCounted').Name
      $go = Wait-For $id { $_.Name -eq 'Print' -and $_.Kind -eq 'Button' }
      Verdict ($said -eq 'Type pages from 1 to 3, as 1-3, 7.' -and -not $go.Element.Current.IsEnabled) 'a page that is not there is said, and nothing is sent' "'$said'"
      Shoot "$look-print-pages"
      (Get-Pattern $line $value).SetValue('1-2')
      Start-Sleep -Milliseconds 700
      $said = (Get-Over $id 'PrintCounted').Name
      Verdict ($said -eq '2 pages') 'and how many there are' "'$said'"
    }
    if ($Whole -and $driver) {
      Step 'two pages printed' {
        $list = Get-Over $id 'PrintPrinter'
        (Get-Pattern $list $expand).Expand()
        (Get-Pattern (Wait-For $id { $_.Name -eq $printer -and $_.Kind -eq 'ListItem' }) $selection).Select()
        (Get-Pattern $list $expand).Collapse()
        $scale = Get-Over $id 'PrintScale'
        (Get-Pattern $scale $expand).Expand()
        (Get-Pattern (Wait-For $id { $_.Name -eq 'Fit to page' -and $_.Kind -eq 'ListItem' }) $selection).Select()
        (Get-Pattern $scale $expand).Collapse()
        Press (Wait-For $id { $_.Name -eq 'Print' -and $_.Kind -eq 'Button' })
        $sent = Wait-For $id { $_.Name -eq "Sent to $printer." -or $_.Name -eq 'Nothing was printed' } 120
        Shoot 'printed'
        Verdict ($sent.Name -eq "Sent to $printer.") 'the window says that the printer has it' "'$($sent.Name)' $((Get-Text $id 'Nothing was printed:*' 1).Name)"
        for ($look_again = 0; $look_again -lt 60 -and -not ((Test-Path $printed) -and (Get-Item $printed).Length -gt 0); $look_again++) { Start-Sleep -Seconds 1 }
        do { $size = (Get-Item $printed).Length; Start-Sleep -Seconds 2 } while ($size -ne (Get-Item $printed).Length)
        $paper = Start-Window "`"$printed`""
        try {
          $title = Get-Title $paper.Id '*of 2*'
          Verdict ($title -like '*of 2*') 'what was printed opens, and has two pages' "'$title'"
          Run-Command $paper.Id 'last page'
          $null = Get-Title $paper.Id '*page 2 of 2*'
          Push-Paper $paper.Id
          Shoot 'printed-opened'
        } finally { if (-not $paper.HasExited) { Stop-Process -Id $paper.Id -Force } }
      }
      Step 'a printer that went away' {
        Come-Forward $id
        Run-Command $id 'print…'
        $null = Wait-For $id { $_.Name -eq 'Print' -and $_.Kind -eq 'Button' -and $_.Element.Current.IsEnabled } 20
        $list = Get-Over $id 'PrintPrinter'
        (Get-Pattern $list $expand).Expand()
        (Get-Pattern (Wait-For $id { $_.Name -eq $printer -and $_.Kind -eq 'ListItem' }) $selection).Select()
        (Get-Pattern $list $expand).Collapse()
        Remove-Printer -Name $printer
        Press (Wait-For $id { $_.Name -eq 'Print' -and $_.Kind -eq 'Button' })
        $up = Wait-Dialogue $id 'Nothing was printed'
        $why = Get-Text $id "$printer did not take the document.*"
        $calls = @(Read-Elements $id | Where-Object { $_.Name -match 'spooled|HRESULT|PrinterNotFound' })
        Shoot 'print-refused'
        Verdict ($up -and $null -ne $why -and $calls.Count -eq 0) 'it is said that nothing was printed, and why, in plain words' "'$($why.Name)', and $($calls.Count) lines of the job's own"
        $detail = Get-Over $id 'PrintDetails'
        (Get-Pattern $detail $expand).Expand()
        $own = Wait-For $id { $_.Name -like '*spooled*' -and $_.Kind -eq 'Text' }
        Verdict ($null -ne $own) 'and what the job itself said is behind Details' "'$($own.Name)'"
        $null = Close-Dialogue $id
      }
    }
  } finally {
    if (-not $held.HasExited) { Stop-Process -Id $id -Force }
    Remove-Printer -Name $printer -ErrorAction SilentlyContinue
    Remove-Item $printed -ErrorAction SilentlyContinue
  }
}
Show-Pages 'light'
Show-FileField 'light'
Show-Printing 'light' -Whole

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

# What a screen reader is told of the pages (ADR 11635), on a document of this script's own: what each element
# is called and is, and the order, are what its structure states. Two pages of 700 by 300 points: on the first a
# heading, a paragraph with a link to the second in its midst, and a field that holds Ada; on the second a
# heading. Without `$Tagged` it is the same pages and no structure.
function New-Told([string]$path, [switch]$Tagged) {
  $stream = { param($words) "<< /Length $($words.Length) >>`nstream`n$words`nendstream" }
  $first = '/H1 <</MCID 0>> BDC BT /F0 24 Tf 60 240 Td (Harbour lights) Tj ET EMC ' +
    '/P <</MCID 1>> BDC BT /F0 12 Tf 60 200 Td (They burn, as ) Tj ET EMC ' +
    '/Link <</MCID 2>> BDC BT /F0 12 Tf 160 200 Td (the list) Tj ET EMC ' +
    '/P <</MCID 3>> BDC BT /F0 12 Tf 220 200 Td ( says.) Tj ET EMC'
  $structure = if ($Tagged) { '/MarkInfo << /Marked true >> /StructTreeRoot 10 0 R' } else { '' }
  Write-Objects $path @(
    "<< /Type /Catalog /Pages 2 0 R /Lang (en-GB) $structure /AcroForm << /Fields [9 0 R] /DA (/F0 12 Tf 0 g) /DR << /Font << /F0 7 0 R >> >> >> >>"
    '<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>'
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Contents 5 0 R /StructParents 0 /Tabs /S /Resources << /Font << /F0 7 0 R >> >> /Annots [8 0 R 9 0 R] >>'
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Contents 6 0 R /StructParents 1 /Resources << /Font << /F0 7 0 R >> >> >>'
    (& $stream $first)
    (& $stream '/H1 <</MCID 0>> BDC BT /F0 24 Tf 60 240 Td (The list) Tj ET EMC')
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>'
    '<< /Type /Annot /Subtype /Link /Rect [160 196 210 212] /StructParent 2 /Dest [4 0 R /Fit] >>'
    '<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /TU (Your name) /V (Ada) /F 4 /Rect [60 80 260 110] /P 3 0 R /StructParent 3 >>'
    '<< /Type /StructTreeRoot /K 11 0 R /ParentTreeNextKey 4 /ParentTree << /Nums [0 [12 0 R 13 0 R 14 0 R 13 0 R] 1 [16 0 R] 2 14 0 R 3 15 0 R] >> >>'
    '<< /Type /StructElem /S /Document /P 10 0 R /K [12 0 R 13 0 R 15 0 R 16 0 R] >>'
    '<< /Type /StructElem /S /H1 /P 11 0 R /Pg 3 0 R /K 0 >>'
    '<< /Type /StructElem /S /P /P 11 0 R /Pg 3 0 R /K [1 14 0 R 3] >>'
    '<< /Type /StructElem /S /Link /P 13 0 R /Pg 3 0 R /K [2 << /Type /OBJR /Obj 8 0 R >>] >>'
    '<< /Type /StructElem /S /Form /P 11 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 9 0 R >> >>'
    '<< /Type /StructElem /S /H1 /P 11 0 R /Pg 4 0 R /K 0 >>')
}
# The page's own elements, in the order they are told in.
function Read-Told([int]$process) {
  @(Read-Elements $process | Where-Object { $_.Element.Current.AutomationId -like 'page-*' })
}
function Show-Told {
  $tagged = Join-Path ([IO.Path]::GetTempPath()) 'quorra-told.pdf'
  $plain = Join-Path ([IO.Path]::GetTempPath()) 'quorra-told-plain.pdf'
  New-Told $tagged -Tagged
  New-Told $plain
  $pages = [System.Windows.Automation.TextPattern]
  $reader = Start-Window $tagged
  $id = $reader.Id
  try {
    Step 'a tagged page told to a screen reader' {
      $null = Wait-For $id { $_.Name -eq 'Harbour lights' } 60
      $told = Read-Told $id
      $found = ($told | ForEach-Object { "$($_.Kind) '$($_.Name)'" }) -join ', '
      Write-Host "the page is told as: $found"
      $order = @('Document page 1 of 2', 'Text Harbour lights', 'Text They burn, as the list says.', 'Hyperlink the list', 'Edit Your name')
      $named = @($told | Where-Object Name | ForEach-Object { "$($_.Kind) $($_.Name)" } | Where-Object { $_ -in $order })
      Verdict (($named -join '|') -eq ($order -join '|')) 'a heading, a paragraph, a link and a field are told in the order of the structure' $found
      $heading = $told | Where-Object Name -eq 'Harbour lights' | Select-Object -First 1
      $level = $heading.Element.GetCurrentPropertyValue([System.Windows.Automation.AutomationElement]::HeadingLevelProperty)
      Verdict ("$level" -match '(Level1|80051)$') 'the heading is one of the first level' "$level"
      $field = $told | Where-Object { $_.Name -eq 'Your name' } | Select-Object -First 1
      $holds = (Get-Pattern $field $value).Current.Value
      Verdict ($holds -eq 'Ada') 'the field says what it holds' "'$holds'"
      # Both begin 60 points from the page's left edge, and the field is 200 points wide.
      $at = $heading.Element.Current.BoundingRectangle
      $box = $field.Element.Current.BoundingRectangle
      $point = $box.Width / 200
      Verdict ([Math]::Abs($at.Left - $box.Left) -le 2 * $point + 2 -and $at.Top -ge $box.Top - 190 * $point -and $at.Bottom -le $box.Top - 110 * $point) `
        'the heading is said to be where it is seen' "the heading at $at, the field at $box"
    }
    Step 'the text of a page by paragraph and by word' {
      $page = Read-Told $id | Where-Object Kind -eq 'Document' | Select-Object -First 1
      $range = (Get-Pattern $page $pages).DocumentRange
      $all = $range.GetText(-1)
      Verdict ($all.StartsWith("Harbour lights`nThey burn, as the list says.")) 'the page has its text' "'$all'"
      $part = $range.FindText('burn', $false, $false)
      $part.ExpandToEnclosingUnit([System.Windows.Automation.Text.TextUnit]::Paragraph)
      $paragraph = $part.GetText(-1)
      $null = $part.Move([System.Windows.Automation.Text.TextUnit]::Word, 1)
      $word = $part.GetText(-1)
      Verdict ($paragraph.Trim() -eq 'They burn, as the list says.' -and $word.Trim() -eq 'burn,') `
        'it is read by paragraph and by word' "the paragraph '$paragraph', a word on '$word'"
      $link = Read-Told $id | Where-Object Kind -eq 'Hyperlink' | Select-Object -First 1
      $words = (Get-Pattern $page $pages).RangeFromChild($link.Element).GetText(-1)
      Verdict ($words.Trim() -eq 'the list') 'a link has its place in the text' "'$words'"
    }
    Step 'a link followed by a screen reader' {
      $page = Read-Told $id | Where-Object Kind -eq 'Document' | Select-Object -First 1
      $page.Element.SetFocus()
      Start-Sleep -Milliseconds 700
      $before = Get-Focus
      Press (Read-Told $id | Where-Object Kind -eq 'Hyperlink' | Select-Object -First 1)
      $next = Wait-For $id { $_.Name -eq 'The list' -and $_.Kind -eq 'Text' }
      $told = Read-Told $id
      $found = ($told | ForEach-Object { "$($_.Kind) '$($_.Name)'" }) -join ', '
      Verdict ($null -ne $next -and 'Harbour lights' -notin $told.Name) 'a link pressed turns the page, and the new page is told' $found
      $after = Get-Focus
      Verdict ($before -eq "Document 'page 1 of 2'" -and $after -eq "Document 'page 2 of 2'") 'the keyboard is on the page that is shown' "$before, then $after"
    }
    Shoot 'told'
  } finally {
    if (-not $reader.HasExited) { Stop-Process -Id $id -Force }
  }
  $reader = Start-Window $plain
  $id = $reader.Id
  try {
    Step 'an untagged page told to a screen reader' {
      $said = Wait-For $id { $_.Name -like 'this document states no logical structure*' } 60
      $told = Read-Told $id
      $found = ($told | ForEach-Object { "$($_.Kind) '$($_.Name)'" }) -join ', '
      Verdict ($null -ne $said -and 'Your name' -in $told.Name) 'a page without a structure says so, and tells of its field' $found
      # No structure says what its words are, so they are no elements of their own and stand in the page's text.
      $page = $told | Where-Object Kind -eq 'Document' | Select-Object -First 1
      $all = (Get-Pattern $page $pages).DocumentRange.GetText(-1)
      Verdict ($all -like '*Harbour lights*They burn, as the list says.*') 'and its words are read in its text' "'$all'"
    }
  } finally {
    if (-not $reader.HasExited) { Stop-Process -Id $id -Force }
  }
}
Show-Told

# A document a confined worker reads, and this window only shows (ADR 11810): opened, turned, found in and saved.
function Show-Confined {
  $letter = Join-Path ([IO.Path]::GetTempPath()) 'quorra-confined.pdf'
  $log = Join-Path ([IO.Path]::GetTempPath()) 'quorra-confined.log'
  New-Document $letter
  $was = [IO.File]::ReadAllBytes($letter)
  $from = Start-Process -FilePath (Resolve-Path $Window).Path -PassThru -RedirectStandardError $log `
    -ArgumentList "--as-delivered --confined --probe `"$letter`""
  $null = $from.Handle
  $id = $from.Id
  try {
    Step 'a document a worker reads' {
      $title = Get-Title $id '*page 1 of 2*'
      Wait-Paper $id
      Set-Size $id $wide 760
      Come-Forward $id
      $reads = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$id AND Name='pdf-view-worker.exe'")
      Verdict ($title -like '*page 1 of 2*' -and $reads.Count -eq 1) 'one worker reads the document this window shows' "'$title'; $($reads.Count) worker(s)"
      $deadline = (Get-Date).AddSeconds(12)
      do { $held = @(Get-Content $log | Where-Object { $_ -like 'probe: the document is read*' }); Start-Sleep -Milliseconds 300 }
      while (-not $held -and (Get-Date) -lt $deadline)
      Verdict ("$held" -like '*in a process of its own*an AppContainer with no capability*') `
        'the worker is in a container that has neither files nor a network' "$held"
      Shoot 'confined'
    }
    Step 'a page turned over a worker' {
      Push $id 600 40
      Type-Keys '{PGDN}'
      $next = Get-Title $id '*page 2 of 2*'
      Type-Keys '{PGUP}'
      $back = Get-Title $id '*page 1 of 2*'
      Verdict ($next -like '*page 2 of 2*' -and $back -like '*page 1 of 2*') 'the page turns there and back' "'$next', then '$back'"
    }
    Step 'a word found over a worker' {
      Push $id 600 40
      Type-Keys '^f'
      $field = Wait-For $id { $_.Name -eq 'Find in document' -and $_.Kind -eq 'Edit' }
      (Get-Pattern $field $value).SetValue('harbour')
      $all = Wait-Said $id 'FindStanding' '1 found'
      $field.Element.SetFocus()
      Type-Keys '{ENTER}'
      $says = Wait-Said $id 'FindStanding' '1 of 1'
      Verdict ($all -eq '1 found' -and $says -eq '1 of 1') 'the word is counted, and Enter goes to it' "'$all', then '$says'"
      Shoot 'confined-found'
      Type-Keys '{ESC}'
    }
    Step 'a menu over a worker' {
      Push $id 600 40
      Type-Keys '^a'
      Push $id 120 248 -Right
      $menu = Read-Under $id 'For the marked words'
      Verdict ($menu.There -and $menu.Lines.Count -gt 0) 'a right click on marked words opens their menu' $menu.Found
      Type-Keys '{ESC}'
    }
    Step 'a change saved over a worker' {
      Fill $id 'Ada'
      Type-Keys '^s'
      $into = Get-Button $id 'Into This File'
      if ($into) { Press $into }
      $says = Get-Text $id 'Saved*' 30
      $now = [IO.File]::ReadAllBytes($letter)
      $begins = $now.Length -gt $was.Length -and [Linq.Enumerable]::SequenceEqual([byte[]]$now[0..($was.Length - 1)], $was)
      Verdict ($null -ne $says -and $begins -and [Text.Encoding]::Latin1.GetString($now).Contains('(Ada)')) `
        'what was typed is in the file, behind everything that was there' "'$($says.Name)', $($was.Length) bytes and then $($now.Length)"
      Shoot 'confined-saved'
    }
    Step 'the window over a worker closed' {
      Close-Window $from
      Wait-Until-Closed $from
      $deadline = (Get-Date).AddSeconds(8)
      do { $left = @(Get-Process pdf-view-worker -ErrorAction SilentlyContinue); Start-Sleep -Milliseconds 300 }
      while ($left -and (Get-Date) -lt $deadline)
      $wrong = @(Get-Content $log | Where-Object { $_ -match 'quorra_\w+:' })
      Verdict ($from.HasExited -and $left.Count -eq 0 -and $wrong.Count -eq 0) 'its worker ends with it, and nothing went wrong on the way' "$($left.Count) worker(s) left; $($wrong -join '; ')"
    }
  } finally {
    if (-not $from.HasExited) { Stop-Process -Id $id -Force }
  }
}
Show-Confined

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
