$ErrorActionPreference='Stop'
$excel=$env:RD_APP -eq 'Excel.Application'
$p=$env:RD_PATH
$q=$env:RD_TERM
$next=$env:RD_NEXT -eq '1'
try {
  $app=$null
  for ($i=0; $i -lt 12 -and !$app; $i++) {
    try { $app=[Runtime.InteropServices.Marshal]::GetActiveObject($env:RD_APP) }
    catch { Start-Sleep -Milliseconds 200 }
  }
  if (!$q) {
    if (!$app) { $app=New-Object -ComObject $env:RD_APP }
    $app.Visible=$true
    $old=$app.AutomationSecurity
    try {
      $app.AutomationSecurity=3
      if ($excel) { $doc=$app.Workbooks.Open($p,0,$true) }
      else { $doc=$app.Documents.Open($p,$false,$true,$false) }
    } finally { $app.AutomationSecurity=$old }
    if ($doc.FullName -ne $p) {exit 2}
    $doc.Activate()
    exit 0
  }
  if (!$app) {exit 2}
  if ($excel) {
    if ($app.ActiveWorkbook.FullName -ne $p) {exit 2}
    $range=$app.ActiveSheet.UsedRange
    $after=$range.Cells.Item($range.Rows.Count,$range.Columns.Count)
    if ($next) { $after=$app.ActiveCell }
    $literal=$q.Replace('~','~~').Replace('*','~*').Replace('?','~?')
    $cell=$range.Find($literal,$after,-4163,2,1,1,$false,$false,$false)
    if (!$cell) {exit 3}
    if ($app.ActiveWorkbook.FullName -ne $p) {exit 2}
    $app.Goto($cell,$true)
  } else {
    $doc=$app.ActiveDocument
    if ($doc.FullName -ne $p) {exit 2}
    $range=$doc.Content
    if ($next) { $range.Start=$app.Selection.End }
    $range.Find.ClearFormatting()
    if (!$range.Find.Execute($q.Replace('^','^^'),$false,$false,$false,$false,$false,$true,0,$false)) {exit 3}
    if ($app.ActiveDocument.FullName -ne $p) {exit 2}
    $range.Select()
  }
  exit 0
} catch {exit 2}
