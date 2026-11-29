# build-vsix.ps1 - bangun vsix EvernightLanguage PENUH (semua ikon SVG + tema + grammar + out JS).
# Strategi: bila vsix versi target belum ada, salin dari vsix terbaru yang ada sebagai templat zip,
# perbarui extension.vsixmanifest ke $Versi, hapus entri kode/ikon lama, lalu tulis ulang seluruh aset
# segar dari disk (package.json, out/, syntaxes/, snippets/, themes/, language-configuration, README, LICENSE, icons/).
param([string]$Versi = "0.1.0")

$ErrorActionPreference = "Stop"
$Dalam        = Split-Path -Parent $MyInvocation.MyCommand.Path
$VsixDasar    = Join-Path $Dalam "evernight-language-$Versi.vsix"
$Out          = $VsixDasar

if (-not (Test-Path -LiteralPath $VsixDasar)) {
    $Kandidat = Get-ChildItem -LiteralPath $Dalam -Filter "evernight-language-*.vsix" |
        Sort-Object Name -Descending |
        Select-Object -First 1
    if (-not $Kandidat) {
        throw "Tidak ada templat .vsix dasar di $Dalam"
    }
    Write-Output ("Menyalin templat VSIX dasar dari: {0}" -f $Kandidat.Name)
    Copy-Item -LiteralPath $Kandidat.FullName -Destination $VsixDasar -Force
}

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$ZipOpsi = [System.IO.Compression.CompressionLevel]::Optimal

function Tulis-Entri([System.IO.Compression.ZipArchive]$Zip, [string]$Nama, [string]$AsalDisk) {
    $E = $Zip.CreateEntry($Nama, $ZipOpsi)
    $S = $E.Open()
    try {
        $B = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $AsalDisk))
        $S.Write($B, 0, $B.Length)
    }
    finally { $S.Close() }
}

function Tulis-Folder-Entri([System.IO.Compression.ZipArchive]$Zip, [string]$FolderDisk, [string]$PrefixZip) {
    if (-not (Test-Path -LiteralPath $FolderDisk)) { return }
    $Semua = @(Get-ChildItem -LiteralPath $FolderDisk -Recurse -File)
    foreach ($F in $Semua) {
        $Rel = $F.FullName.Substring($FolderDisk.Length + 1) -replace "\\", "/"
        Tulis-Entri $Zip ($PrefixZip + "/" + $Rel) $F.FullName
    }
}

# --- Folder ikon di disk (tema gabungan + 353 SVG Symbols). ---
$FolderIkon  = Join-Path $Dalam "icons"
$BerkasIkon  = @(Get-ChildItem -LiteralPath $FolderIkon -Recurse -File)
Write-Output ("berkas ikon di disk: {0}" -f $BerkasIkon.Count)
$JumlahSVG   = @($BerkasIkon | Where-Object { $_.Extension -eq ".svg" }).Count
Write-Output ("SVG di disk         : {0}" -f $JumlahSVG)
if ($JumlahSVG -lt 300) { throw "SVG < 300 - cek folder icons\icons\files & icons\folders" }

# --- Buka zip vsix (Update). ---
$FS = [IO.File]::Open($VsixDasar, [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite)
$Zip = New-Object System.IO.Compression.ZipArchive($FS, [System.IO.Compression.ZipArchiveMode]::Update)
try {
    # Perbarui versi pada extension.vsixmanifest
    $ManifestEntri = $Zip.GetEntry("extension.vsixmanifest")
    if (-not $ManifestEntri) { throw "extension.vsixmanifest tidak ditemukan di templat VSIX" }
    $Reader = New-Object System.IO.StreamReader($ManifestEntri.Open(), [System.Text.Encoding]::UTF8)
    $ManifestTeks = $Reader.ReadToEnd()
    $Reader.Close()
    $ManifestBaru = [System.Text.RegularExpressions.Regex]::Replace(
        $ManifestTeks,
        '(<Identity\b[^>]*\bVersion=")[^"]+(")',
        ('${1}' + $Versi + '${2}')
    )
    $ManifestEntri.Delete()
    $EntriManBaru = $Zip.CreateEntry("extension.vsixmanifest", $ZipOpsi)
    $Writer = New-Object System.IO.StreamWriter($EntriManBaru.Open(), (New-Object System.Text.UTF8Encoding($false)))
    $Writer.Write($ManifestBaru)
    $Writer.Close()

    # Hapus entri lama agar diganti versi terbaru dari disk
    $Hapus = @($Zip.Entries | Where-Object {
        $_.FullName -like "extension/icons/*" -or
        $_.FullName -like "extension/out/*" -or
        $_.FullName -like "extension/syntaxes/*" -or
        $_.FullName -like "extension/snippets/*" -or
        $_.FullName -like "extension/themes/*" -or
        $_.FullName -eq "extension/package.json" -or
        $_.FullName -eq "extension/language-configuration.json" -or
        $_.FullName -eq "extension/LICENSE.txt" -or
        $_.FullName -eq "extension/LICENSE" -or
        $_.FullName -eq "extension/readme.md" -or
        $_.FullName -eq "extension/README.md"
    })
    Write-Output ("entri lama dihapus: {0}" -f $Hapus.Count)
    foreach ($H in $Hapus) { $H.Delete() }

    Tulis-Entri $Zip "extension/package.json" (Join-Path $Dalam "package.json")
    Tulis-Entri $Zip "extension/language-configuration.json" (Join-Path $Dalam "language-configuration.json")
    if (Test-Path -LiteralPath (Join-Path $Dalam "LICENSE")) {
        Tulis-Entri $Zip "extension/LICENSE.txt" (Join-Path $Dalam "LICENSE")
    }
    if (Test-Path -LiteralPath (Join-Path $Dalam "README.md")) {
        Tulis-Entri $Zip "extension/readme.md" (Join-Path $Dalam "README.md")
    }

    Tulis-Folder-Entri $Zip (Join-Path $Dalam "out") "extension/out"
    Tulis-Folder-Entri $Zip (Join-Path $Dalam "syntaxes") "extension/syntaxes"
    Tulis-Folder-Entri $Zip (Join-Path $Dalam "snippets") "extension/snippets"
    Tulis-Folder-Entri $Zip (Join-Path $Dalam "themes") "extension/themes"
    Tulis-Folder-Entri $Zip $FolderIkon "extension/icons"
}
finally {
    $Zip.Dispose()
    $FS.Close()
}

Write-Output ("SELESAI: {0}" -f $Out)
Write-Output ("Ukuran : {0:N0} byte" -f (Get-Item -LiteralPath $Out).Length)

# --- Verifikasi isi (read-only, bounded). ---
$Verifikasi = @(
    "extension/package.json",
    "extension/icons/evernight-icon-theme.json",
    "extension/icons/evernight-file.png",
    "extension/icons/evernight-icon.png",
    "extension/icons/icons/files/angular.svg",
    "extension/icons/icons/folders/folder.svg",
    "extension/syntaxes/evernight.tmLanguage.json",
    "extension/syntaxes/evernight-html-injection.tmLanguage.json",
    "extension/snippets/eve.json",
    "extension/out/extension.js",
    "extension.vsixmanifest",
    "[Content_Types].xml"
)
$ZR = [System.IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Out))
try {
    $Nama = @($ZR.Entries | ForEach-Object { $_.FullName })
    $ManE = $ZR.GetEntry("extension.vsixmanifest")
    $ManR = New-Object System.IO.StreamReader($ManE.Open(), [System.Text.Encoding]::UTF8)
    $ManContent = $ManR.ReadToEnd()
    $ManR.Close()
}
finally { $ZR.Dispose() }

$Gagal = $false
foreach ($V in $Verifikasi) {
    if ($Nama -contains $V) { Write-Output ("OK  {0}" -f $V) }
    else { Write-Output ("MISSING  {0}" -f $V); $Gagal = $true }
}
if ($ManContent -match ('Version="' + [Regex]::Escape($Versi) + '"')) {
    Write-Output ("OK  extension.vsixmanifest Version=""{0}""" -f $Versi)
} else {
    Write-Output ("MISSING  extension.vsixmanifest Version=""{0}""" -f $Versi)
    $Gagal = $true
}
$JumlahSVGZX = @($Nama | Where-Object { $_ -like "extension/icons/icons/*.svg" }).Count
Write-Output ("SVG di vsix  : {0}" -f $JumlahSVGZX)
if ($JumlahSVGZX -lt 300) {
    Write-Output "PERINGATAN: SVG < 300 - cek folder icons\icons\files & icons\folders"
    $Gagal = $true
}
if ($Gagal) { exit 2 }
exit 0
