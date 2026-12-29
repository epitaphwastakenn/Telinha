param(
    [string]$Notes = "",
    [switch]$NoAndroid,
    [switch]$KeepAndroid,
    [switch]$SkipBuild,
    [switch]$SkipSmoke,
    [switch]$Force
)
$ErrorActionPreference = "Stop"
if ($KeepAndroid) { $NoAndroid = $true }
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$root = Split-Path $PSScriptRoot -Parent
$repo = if ($env:TELINHA_REPO) { $env:TELINHA_REPO } else { "epitaphwastakenn/Telinha" }
$gitBash = Join-Path (Split-Path (Split-Path (Get-Command git).Source -Parent) -Parent) "bin\bash.exe"
$bash = if (Test-Path $gitBash) { $gitBash } else { "bash" }

$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
$version = $version -replace '\+', '.'
Write-Host "Versão local: $version  ·  Repositório: $repo"

$changelog = [IO.File]::ReadAllLines("$root\CHANGELOG.md")
$start = [Array]::FindIndex($changelog, [Predicate[string]] { param($line) $line -match "^## $([regex]::Escape($version))(\s|$)" })
if ($start -lt 0) { throw "CHANGELOG.md não tem uma seção '## $version'. Escreva as novidades antes de publicar." }
$section = @()
for ($i = $start + 1; $i -lt $changelog.Length -and $changelog[$i] -notmatch '^## '; $i++) {
    $section += $changelog[$i]
    if (-not $Notes -and $changelog[$i] -match '^>\s*(.+)$') { $Notes = $Matches[1].Trim() }
}
$body = ($section -join "`n").Trim()

try { $published = Invoke-RestMethod "https://github.com/$repo/releases/latest/download/latest.json" -TimeoutSec 15 } catch { $published = $null }
if ($published) {
    Write-Host "Versão publicada: $($published.version)"
    if (-not $Force -and [version]$published.version -ge [version]$version) {
        throw "A versão $version não é maior que a publicada ($($published.version)). Aumente a versão em Cargo.toml ou use -Force."
    }
}

if (-not $SkipBuild) {
    if (-not (Get-Command nasm -ErrorAction SilentlyContinue)) { Write-Warning "NASM fora do PATH: o OpenH264 sai sem SIMD e o encoder reserva gasta mais processador." }
    Remove-Item Env:SEALSCREEN_API_URL -ErrorAction SilentlyContinue
    Remove-Item Env:TELINHA_RELEASES_URL -ErrorAction SilentlyContinue
    Push-Location "$root\cloudflare\worker"
    try { if (-not (Test-Path "node_modules\esbuild")) { npm install; if ($LASTEXITCODE) { throw "npm install do Worker falhou" } } } finally { Pop-Location }
    Push-Location "$root\web"
    try { npm run build; if ($LASTEXITCODE) { throw "npm run build falhou" } } finally { Pop-Location }
    Push-Location $root
    try { cargo build -p telinha-desktop --release; if ($LASTEXITCODE) { throw "cargo build falhou" } } finally { Pop-Location }
    if (-not $NoAndroid) {
        & $bash "$root/scripts/build-android.sh" --release
        if ($LASTEXITCODE) { throw "o build do Android falhou. Use -NoAndroid para publicar só o Windows." }
    }
}

$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$root\target" }
$exe = "$target\release\Telinha.exe"
$manifestPath = "$target\release\latest.json"
$env:TELINHA_NOTES = $Notes
node "$root\scripts\sign-release.mjs" $exe $version $manifestPath
if ($LASTEXITCODE) { throw "não foi possível assinar a versão. Rode 'node scripts/new-release-key.mjs' se ainda não existe uma chave." }

$apk = "$root\crates\desktop\gen\android\app\build\outputs\apk\universal\release\app-universal-release.apk"
$apkManifest = "$target\release\latest-android.json"
if (-not $NoAndroid) {
    if (-not (Test-Path $apk)) { throw "APK não encontrado em $apk. Rode scripts/build-android.sh --release ou use -NoAndroid." }
    if (-not $SkipSmoke) {
        $sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { "E:\Android\Sdk" }
        $adb = if (Test-Path "$sdk\platform-tools\adb.exe") { "$sdk\platform-tools\adb.exe" } else { "adb" }
        $emulator = (& $adb devices) | ForEach-Object { if ($_ -match '^(emulator-\d+)\s+device') { $Matches[1] } } | Select-Object -First 1
        if (-not $emulator) { throw "Nenhum emulador Android ligado para abrir o APK antes de publicar. Ligue um emulador e rode de novo (-SkipSmoke publica sem esse teste)." }
        $env:ADB = $adb
        $env:ANDROID_SERIAL = $emulator
        & $bash "$root/scripts/smoke-android.sh" $apk
        if ($LASTEXITCODE) { throw "o APK desta versão não abriu no emulador. Nada foi publicado." }
    }
    node "$root\scripts\sign-release.mjs" $apk $version $apkManifest android
    if ($LASTEXITCODE) { throw "não foi possível assinar o APK" }
}

$token = $env:GITHUB_TOKEN
if (-not $token -and (Get-Command gh -ErrorAction SilentlyContinue)) { $token = (gh auth token) }
if (-not $token) {
    $request = [IO.Path]::GetTempFileName()
    [IO.File]::WriteAllText($request, "protocol=https`nhost=github.com`n`n")
    $filled = cmd /c "git credential fill < `"$request`""
    Remove-Item $request
    $token = ($filled | Where-Object { $_ -like 'password=*' }) -replace '^password=', ''
}
if (-not $token) { throw "Sem acesso ao GitHub. Defina GITHUB_TOKEN com um token que possa escrever no repositório." }
$headers = @{ Authorization = "Bearer $token"; Accept = "application/vnd.github+json"; "User-Agent" = "telinha-publish" }

function Send-Json($method, $url, $data) {
    $bytes = [Text.Encoding]::UTF8.GetBytes(($data | ConvertTo-Json -Compress))
    Invoke-RestMethod -Method $method -Uri $url -Headers $headers -ContentType "application/json; charset=utf-8" -Body $bytes
}

function Send-Asset($release, $path, $name, $type) {
    Write-Host "Enviando $name…"
    Invoke-RestMethod -Method Post -Uri "https://uploads.github.com/repos/$repo/releases/$($release.id)/assets?name=$name" -Headers $headers -ContentType $type -InFile $path -TimeoutSec 1800 | Out-Null
}

$release = Send-Json Post "https://api.github.com/repos/$repo/releases" @{ tag_name = "v$version"; name = "Telinha $version"; body = $body; draft = $true }
Send-Asset $release $exe "Telinha.exe" "application/vnd.microsoft.portable-executable"
if (-not $NoAndroid) {
    Send-Asset $release $apk "Telinha.apk" "application/vnd.android.package-archive"
    Send-Asset $release $apkManifest "latest-android.json" "application/json"
}
if ($KeepAndroid) {
    $kept = New-Item -ItemType Directory -Force "$target\release\android-atual"
    foreach ($name in @("Telinha.apk", "latest-android.json")) { Invoke-WebRequest "https://github.com/$repo/releases/latest/download/$name" -OutFile "$kept\$name" -UseBasicParsing -TimeoutSec 600 }
    Send-Asset $release "$kept\Telinha.apk" "Telinha.apk" "application/vnd.android.package-archive"
    Send-Asset $release "$kept\latest-android.json" "latest-android.json" "application/json"
}
Send-Asset $release $manifestPath "latest.json" "application/json"
Send-Json Patch "https://api.github.com/repos/$repo/releases/$($release.id)" @{ draft = $false; make_latest = "true" } | Out-Null

Write-Host "Versão $version publicada em https://github.com/$repo/releases/tag/v$version. Os apps abertos a partir de agora vão se atualizar sozinhos."
