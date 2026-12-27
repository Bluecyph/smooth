#Requires -Version 7.4
# Run from PowerShell on Windows, passing the local Smooth review checkout.
# The output directory must be new. All changes stay in the exported copy.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Source,
    [Parameter(Mandatory)][string]$Destination,
    [string]$Revision='HEAD',
    [switch]$PrepareOnly
)
$ErrorActionPreference='Stop'
$sourcePath=(Resolve-Path -LiteralPath $Source).Path
$patch=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot 'examples.patch')).Path
$output=[IO.Path]::GetFullPath($Destination, $pwd.Path)
if (Test-Path -LiteralPath $output) {throw 'Choose a fresh destination directory outside the checkout.'}
if ($output.StartsWith($sourcePath+'\', [StringComparison]::OrdinalIgnoreCase)) {throw 'Choose a destination outside the checkout.'}
$null=[IO.Directory]::CreateDirectory($output)
$archive=Join-Path $output 'source.zip'
$copy=Join-Path $output 'demo'
$revisionId=git -C $sourcePath rev-parse --verify --end-of-options "$Revision^{commit}"
if ($LASTEXITCODE) {throw 'Unknown source revision.'}
git -C $sourcePath archive --format=zip --output=$archive $revisionId
if ($LASTEXITCODE) {throw 'Could not export source.'}
[IO.Compression.ZipFile]::ExtractToDirectory($archive, $copy)
Push-Location -LiteralPath $copy
$priorTarget=$env:CARGO_TARGET_DIR
try {
    git apply --no-index --check $patch
    if ($LASTEXITCODE) {throw 'The fixture patch does not match this revision.'}
    git apply --no-index $patch
    if ($LASTEXITCODE) {throw 'Could not apply fixture patch.'}
    if ($PrepareOnly) {return}
    $env:CARGO_TARGET_DIR=Join-Path $copy 'target'
    cargo build --locked --offline -p smooth-shell
    if ($LASTEXITCODE) {throw 'Build failed. Use the Windows build tools with cached Cargo dependencies.'}
    $exe = (Resolve-Path .\target\debug\smooth.exe).Path
    $outDir = [IO.Directory]::CreateDirectory((Join-Path $output "images")).FullName
    $logs = [IO.Directory]::CreateDirectory((Join-Path $pwd 'logs')).FullName
    foreach ($variant in @('dark','light','de')) {
        $theme = if ($variant -eq 'light') {'light'} else {'dark'}
        $lang = if ($variant -eq 'de') {'de'} else {'en'}
        foreach ($case in @('primary','secondary','whole','reorder','gap','pinned','url','start','clock','home','clock-row','commands','app','site','clients','clients-off','cached','workspace')) {
            $out = Join-Path $outDir "$case-$variant.png"
            $err = Join-Path $logs "$case-$variant.log"
            $p = Start-Process -FilePath $exe -WindowStyle Hidden -ArgumentList @('--render',"review-$case",('"' + $out + '"'),$lang,$theme,'indicator=line') -RedirectStandardError $err -Wait -PassThru
            if ($p.ExitCode -ne 0 -or !(Test-Path $out)) {throw "Failed $case $variant $($p.ExitCode)"}
            if (Get-Content $err) {"$case $variant";Get-Content $err}
        }
    }
    Get-ChildItem -Path $outDir | Measure-Object Length -Sum
} finally {
    $env:CARGO_TARGET_DIR=$priorTarget
    Pop-Location
}
