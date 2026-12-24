$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$downloads = "C:\bench\downloads"
$portable = "C:\bench\apps"
New-Item -ItemType Directory -Force $downloads, $portable | Out-Null

function Get-Release($repo, $pattern) {
    $headers = if ($env:GH_TOKEN) { @{ Authorization = "Bearer $env:GH_TOKEN" } } else { @{} }
    $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers $headers
    $asset = $release.assets | Where-Object { $_.name -match $pattern } | Select-Object -First 1
    if (-not $asset) { throw "No asset matching $pattern in $repo" }
    $file = Join-Path $downloads $asset.name
    Invoke-WebRequest $asset.browser_download_url -OutFile $file
    @{ File = $file; Version = $release.tag_name -replace '^(v|core@)', '' }
}

function Find-Exe($roots, $name) {
    $found = foreach ($root in $roots) {
        if (Test-Path $root) { Get-ChildItem $root -Recurse -Filter $name -ErrorAction SilentlyContinue }
    }
    $exe = $found | Sort-Object Length -Descending | Select-Object -First 1
    if (-not $exe) {
        $present = foreach ($root in $roots) { if (Test-Path $root) { Get-ChildItem $root -Recurse -Filter *.exe -ErrorAction SilentlyContinue } }
        throw "Could not find $name after installing. Programs there: $(($present.FullName) -join ', ')"
    }
    $exe.FullName
}

function Find-MainExe($folder) {
    $exe = Get-ChildItem $folder -Filter *.exe | Where-Object { $_.Name -notmatch 'unins' } | Sort-Object Length -Descending | Select-Object -First 1
    if (-not $exe) { throw "No program at the top of $folder" }
    $exe.FullName
}

function Stop-App($name) {
    Get-Process -Name $name -ErrorAction SilentlyContinue | Stop-Process -Force
}

function Expand-Portable($file, $folder) {
    $target = Join-Path $portable $folder
    Expand-Archive $file $target -Force
    $target
}

function Add-App($steps) {
    try { & $steps } catch { Write-Warning "Skipped: $_" }
}

$apps = @()

function Get-ArcBuild($run) {
    $folder = Join-Path $downloads "arc-build"
    gh run download $run --name windows --dir $folder --repo $env:GITHUB_REPOSITORY
    $file = Get-ChildItem $folder -Recurse -Filter "Arc-windows-x64-setup.exe" | Select-Object -First 1
    if (-not $file) { throw "No Windows installer in build run $run" }
    @{ File = $file.FullName; Version = "build $run" }
}

Add-App {
    $arc = if ($env:ARC_BUILD_RUN) { Get-ArcBuild $env:ARC_BUILD_RUN } else { Get-Release "Muhammad-Owais-Warsi/arc" '^Arc-windows-x64-setup\.exe$' }
    Start-Process $arc.File -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES" -Wait
    $folder = "$env:LOCALAPPDATA\Programs\Arc"
    $script:apps += @{ name = "Arc"; version = $arc.Version; exe = (Find-Exe @($folder) "arc.exe"); folder = $folder }
}

Add-App {
    $postmanFile = Join-Path $downloads "postman-setup.exe"
    Invoke-WebRequest "https://dl.pstmn.io/download/latest/win64" -OutFile $postmanFile
    Start-Process $postmanFile -ArgumentList "-s" -Wait
    Start-Sleep 20
    Stop-App "Postman"
    $folder = "$env:LOCALAPPDATA\Postman"
    $exe = Find-Exe @($folder) "Postman.exe"
    $script:apps += @{ name = "Postman"; version = (Get-Item $exe).VersionInfo.ProductVersion; exe = $exe; folder = $folder }
}

Add-App {
    $insomnia = Get-Release "Kong/insomnia" '^Insomnia\.Core-nsis-.*\.exe$'
    $folder = "C:\bench\installed\insomnia"
    Start-Process $insomnia.File -ArgumentList "/S", "/D=$folder" -Wait
    Stop-App "Insomnia"
    $script:apps += @{ name = "Insomnia"; version = $insomnia.Version; exe = (Find-Exe @($folder, "$env:LOCALAPPDATA\Programs\insomnia") "Insomnia.exe"); folder = $folder }
}

Add-App {
    $bruno = Get-Release "usebruno/bruno" '_x64_win\.zip$'
    $folder = Expand-Portable $bruno.File "bruno"
    $script:apps += @{ name = "Bruno"; version = $bruno.Version; exe = (Find-Exe @($folder) "Bruno.exe"); folder = $folder }
}

Add-App {
    $yaak = Get-Release "mountain-loop/yaak" '_x64-setup\.exe$'
    $folder = "C:\bench\installed\yaak"
    Start-Process $yaak.File -ArgumentList "/S", "/D=$folder" -Wait
    Stop-App "yaak"
    $script:apps += @{ name = "Yaak"; version = $yaak.Version; exe = (Find-MainExe $folder); folder = $folder }
}

Add-App {
    $hoppscotch = Get-Release "hoppscotch/releases" '^Hoppscotch_Cloud_win_x64_portable\.zip$'
    $folder = Expand-Portable $hoppscotch.File "hoppscotch"
    $script:apps += @{ name = "Hoppscotch"; version = $hoppscotch.Version; exe = (Find-Exe @($folder) "*.exe"); folder = $folder }
}

foreach ($app in $apps) { Write-Host "$($app.name) $($app.version): $($app.exe)" }
$apps | ConvertTo-Json | Set-Content -Encoding utf8 C:\bench\apps.json
