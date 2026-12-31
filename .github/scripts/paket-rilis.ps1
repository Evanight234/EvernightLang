param(
    [Parameter(Mandatory)][string]$Versi,
    [string]$Keluar = "dist"
)
$ErrorActionPreference = "Stop"
if ($Versi -notmatch '^\d+\.\d+\.\d+$' -or $Versi -cne (Get-Content version/version -Raw).Trim()) {
    throw "Versi kandidat tidak cocok"
}
$exe = "target/release/evernight.exe"
$hasil = & $exe --versi
if ($LASTEXITCODE -or $hasil -cne "EvernightLanguage v$Versi") { throw "Versi CLI salah" }
$nama = "evernight-$Versi-windows-x64"
$vsix = "evernight-language-$Versi.vsix"
$arsip = [IO.Compression.ZipFile]::OpenRead((Resolve-Path "version/$vsix").Path)
try {
    $reader = [IO.StreamReader]::new($arsip.GetEntry("extension/package.json").Open())
    try { $manifest = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
    if ($manifest.version -cne $Versi) { throw "Versi ekstensi salah" }
} finally { $arsip.Dispose() }

$isi = Join-Path $Keluar $nama
if (Test-Path $isi) { throw "Gunakan direktori keluaran baru" }
foreach ($d in 'bin','docs','extensions','setup') {
    New-Item -ItemType Directory -Force -Path "$isi/$d" | Out-Null
}
Copy-Item $exe "$isi/bin/evernight.exe"
Copy-Item kill.cmd,kill.ps1,update.cmd,update.ps1 "$isi/bin"
Copy-Item LICENSE $isi
Copy-Item "version/$vsix" "$isi/extensions"
Copy-Item "installer/dist/EvernightLanguage-$Versi-Setup.exe" "$isi/setup/Setup.exe"
Copy-Item "version/catatan-$Versi.txt" "$isi/docs"
Copy-Item "paket/$nama/docs/PANDUAN.txt" "$isi/docs"
Copy-Item "$isi/docs/PANDUAN.txt" "$isi/BACA-AKU.txt"
Set-Content "$isi/versi.txt" $Versi -Encoding ASCII
$zip = Join-Path $Keluar "$nama.zip"
Compress-Archive -Path $isi -DestinationPath $zip -CompressionLevel Optimal
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $nama.zip" | Set-Content "$Keluar/SHA256SUMS.txt" -Encoding ASCII
Write-Host "$zip $hash"
