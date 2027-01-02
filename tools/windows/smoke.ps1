# Starts Junction on a small Git project on a real Windows and takes a
# screenshot. Fails when the app ends by itself or shows no window.
param([Parameter(Mandatory)][string]$Exe, [string]$Out = "out", [int]$Seconds = 25)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force $Out | Out-Null
$Exe = (Resolve-Path $Exe).Path

$project = Join-Path ([IO.Path]::GetTempPath()) "junction-smoke"
Remove-Item -Recurse -Force $project -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$project/src" | Out-Null
Set-Content "$project/src/Main.kt" "fun main() {`n    val greeting = `"hello`"`n    println(greeting)`n}"
Set-Content "$project/README.md" "# Demo"
git -C $project init -q -b main
git -C $project add .
git -C $project -c user.name=ci -c user.email=ci@example.com commit -qm "First commit"
Add-Content "$project/README.md" "A local change"

$app = Start-Process $Exe -ArgumentList "`"$project`"" -PassThru
Start-Sleep $Seconds
$app.Refresh()

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$bitmap = New-Object Drawing.Bitmap $screen.Width, $screen.Height
$graphics = [Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen($screen.Location, [Drawing.Point]::Empty, $screen.Size)
$bitmap.Save((Join-Path (Resolve-Path $Out) "smoke.png"))
# Also in the log: agents can read logs, but not the host artifacts are on
# (`tools/windows/win.sh ci-shot` takes it out).
$codec = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq "image/jpeg"
$quality = New-Object Drawing.Imaging.EncoderParameters 1
$quality.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 80L
$stream = New-Object IO.MemoryStream
$bitmap.Save($stream, $codec, $quality)
$text = [Convert]::ToBase64String($stream.ToArray())
Write-Host "::group::Screenshot (JPEG, base64)"
for ($i = 0; $i -lt $text.Length; $i += 4000) {
    Write-Host ("SHOT:" + $text.Substring($i, [Math]::Min(4000, $text.Length - $i)))
}
Write-Host "::endgroup::"

Get-ChildItem "$env:APPDATA/Junction/*.log" -ErrorAction SilentlyContinue | ForEach-Object {
    Copy-Item $_ $Out
    Write-Host "== $($_.Name)"
    Get-Content $_ -Tail 40
}
if ($app.HasExited) { throw "Junction ended by itself with exit code $($app.ExitCode)" }
if ($app.MainWindowHandle -eq 0) { throw "Junction shows no window" }
Write-Host "Window: $($app.MainWindowTitle), memory: $([int]($app.WorkingSet64 / 1MB)) MB"
Stop-Process $app
