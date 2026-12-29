# Jalankan Cargo tanpa menulis target ke USB. Contoh: .\dev-local.ps1 test --workspace
$ErrorActionPreference = 'Stop'
$oldTarget = $env:CARGO_TARGET_DIR
$oldJobs = $env:CARGO_BUILD_JOBS
Push-Location -LiteralPath $PSScriptRoot
try {
    $env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'EvernightLang\cargo-target'
    if (!$oldJobs) { $env:CARGO_BUILD_JOBS = '2' }
    if (!$args.Count) { $args = @('test', '--workspace', '--locked') }
    & cargo @args
    $result = $LASTEXITCODE
} finally {
    $env:CARGO_TARGET_DIR = $oldTarget
    $env:CARGO_BUILD_JOBS = $oldJobs
    Pop-Location
}
exit $result
