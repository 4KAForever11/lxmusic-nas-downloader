param([string]$MakeNSIS)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    if (!$MakeNSIS) { $MakeNSIS = (Get-Command makensis.exe -ErrorAction SilentlyContinue).Source }
    if (!$MakeNSIS) {
        $MakeNSIS = Get-ChildItem "$env:LOCALAPPDATA/electron-builder/Cache/nsis-*/*/makensis.exe" | Select-Object -First 1 -ExpandProperty FullName
    }
    if (!$MakeNSIS) { throw 'NSIS 3 required' }
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "([^"]+)"').Matches[0].Groups[1].Value
    $out = (New-Item -ItemType Directory -Force "../release-rust-$version").FullName
    $base = "$out\Luoxue-Music-Rust-$version"
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'cargo failed' }
    Copy-Item target\release\luoxue-rust.exe "$base-Portable.exe"
    Copy-Item ..\LICENSE, LICENSE-Lucide.txt, README.md $out
    & $MakeNSIS /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" "/DOUTPUT=$base-Setup.exe" installer.nsi
    if ($LASTEXITCODE) { throw 'NSIS failed' }
    Get-FileHash "$base-Portable.exe","$base-Setup.exe" | ForEach-Object {
        "$($_.Hash)  $([IO.Path]::GetFileName($_.Path))"
    } | Set-Content "$out\SHA256SUMS.txt" -Encoding ascii
    $assets = foreach ($file in (Get-Item "$base-Portable.exe","$base-Setup.exe")) {
        [ordered]@{
            name = $file.Name
            size = $file.Length
            digest = "sha256:" + (Get-FileHash -LiteralPath $file.FullName).Hash.ToLowerInvariant()
            state = 'uploaded'
            browser_download_url = "https://github.com/4KAForever11/lxmusic-nas-downloader/releases/download/v$version/$($file.Name)"
        }
    }
    [ordered]@{schema=1;tag_name="v$version";assets=@($assets)} | ConvertTo-Json -Depth 4 |
        Set-Content "$out\update.json" -Encoding ascii
    Get-ChildItem $out
} finally {
    Pop-Location
}
