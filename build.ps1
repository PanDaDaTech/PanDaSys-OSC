#Requires -Version 7
$ErrorActionPreference = 'Stop'

# 切换到当前目录
Set-Location $PSScriptRoot

# 下载文件

function Test-Hashes {
    param (
        [hashtable]$Hashes,
        [string]$Algorithm
    )
    return $Hashes.GetEnumerator() | ForEach-Object {
        $file = $_.Key
        $expectedHash = $_.Value
        Write-Host -ForegroundColor Blue "Verifying $file $Algorithm hash ..."
        Write-Host -ForegroundColor Gray "Expected: $expectedHash"
        $actualHash = (Get-FileHash -Path $file -Algorithm $Algorithm).Hash
        Write-Host -ForegroundColor Gray "Actual  : $actualHash"
        if ($actualHash -ne $expectedHash) {
            # return $false
            Write-Error "$file hash not match."
        }
        else {
            Write-Host -ForegroundColor Green "$file hash match."
        }
    }
}
function Test-SHA256 ([hashtable]$Hashes) { return Test-Hashes -Hashes $Hashes -Algorithm "SHA256" }

function Invoke-RobustRequest {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Uri,
        [Parameter(Mandatory = $true)]
        [string]$OutFile
    )
    if ([string]::IsNullOrWhiteSpace($Uri)) {
        throw "URL cannot be null or empty! OutFile: $OutFile"
    }

    for ($retry = 1; $retry -le 3; $retry++) {
        try {
            Invoke-WebRequest -Uri $Uri -OutFile $OutFile -ConnectionTimeoutSeconds 5 -AllowInsecureRedirect
            return
        }
        catch {
            if ($retry -eq 3) {
                throw "Failed after 3 retries! URL: '$Uri', Error: $_"
            }
            Write-Host "Retry $retry failed for '$Uri', trying again ($retry / 3)... Error: $_"
            Start-Sleep -Seconds 2
        }
    }
}
    
function Get-LanzouFile {
    param(
        [Parameter(Mandatory = $true, Position = 0)]
        [string]
        $Uri,
        
        [Parameter(Mandatory = $true, Position = 1)]
        [string]
        $OutFile
    )
    
    Write-Host "Downloading $Uri to $OutFile..."
    try {
        Write-Host "Using api.xrgzs.top to parse link..."
        Invoke-RobustRequest -Uri "https://api.xrgzs.top/sdlp/lanzou/?type=down&url=$Uri" -OutFile $OutFile
    }
    catch {
        try {
            Write-Host "Using lz.qaiu.top to parse link..."
            Invoke-RobustRequest -Uri "https://lz.qaiu.top/parser?url=$Uri" -OutFile $OutFile
        }
        catch {
            Write-Error "Failed to download $Uri. ($_)"
        }
    }
}

# 检查
if (Test-Path "$env:NSISDIR\makensis.exe") {
    $nsisDir = "$env:NSISDIR"
}
elseif (Test-Path "C:\Program Files (x86)\NSIS\makensis.exe") {
    $nsisDir = "C:\Program Files (x86)\NSIS"
}
else {
    Write-Host "Cannot find nsis!"
    exit 1
}
Write-Host "version: $env:GITHUB_WORKFLOW_VERSION"
Write-Host "nsisDir: $nsisDir"
if (Test-Path 'osc\HEU.exe') {
    Write-Host "HEU.exe already exists."
}
else {
    # 下载所需文件
    # Get-LanzouFile -Uri "https://xrgzs.lanzouv.com/idHOf2bfs3te" -OutFile "osc\xrkms\KMS_VL_ALL_AIO.cmd"
    Invoke-RobustRequest -Uri "https://nos.netease.com/ysf/bb28b9686ffcacb2876588c53377c00a.cmd" -OutFile "osc\xrkms\KMS_VL_ALL_AIO.cmd"
    # Get-LanzouFile -Uri "https://xrgzs.lanzoum.com/ivVCK3nlbwxe" -OutFile "osc\xrkms\HEU.exe"
    Invoke-RobustRequest -Uri "https://nos.netease.com/ysf/952745b06c87be10fad90403f9c8f5d6.exe" -OutFile "osc\xrkms\HEU.exe"
    # Get-LanzouFile -Uri "https://xrgzs.lanzouv.com/iqnTr2wxjufc" -OutFile "osc\xrsoft.exe"
    Invoke-RobustRequest -Uri "https://raw.githubusercontent.com/massgravel/Microsoft-Activation-Scripts/refs/heads/master/MAS/Separate-Files-Version/Activators/TSforge_Activation.cmd" -OutFile "osc\xrkms\TSforge_Activation.cmd"

    # 下载其他文件
    Invoke-RobustRequest -Uri "https://pan.qzyun.net/f/MlLjf0/oscoffline.bat" -OutFile "osc\oscoffline.bat" -ErrorAction Stop
}

# 验证文件
Test-SHA256 -Hashes @{
    "osc\xrkms\KMS_VL_ALL_AIO.cmd" = "FB229FDCBA766AC801C635CF398ACA3158B25A659FBB7326946E951B5ED0EACA"
    "osc\xrkms\HEU.exe"            = "C90C4330DFB4917462B15C35D7A0AF5FA926C4922AC5AADD9978A844B1193FA6"
}

# 构建
if (-not $env:GITHUB_WORKFLOW_VERSION) {
    $env:GITHUB_WORKFLOW_VERSION = "2.6.0.0"
}
Set-Content -Path "osc\apifiles\Version.txt" -Value $env:GITHUB_WORKFLOW_VERSION

# 下载 Tag 构建发布的原生部署背景成品（Wall），而非在主项目 CI 中重复编译 C++
$wallReleaseTag = if ($env:PANDASYS_WALL_RELEASE_TAG) { $env:PANDASYS_WALL_RELEASE_TAG } else { 'wall-v1.0.0' }
Write-Host "Downloading PanDaSys Wall release asset ($wallReleaseTag) ..."
$wallTempDir = Join-Path $env:TEMP ("pandasys-wall-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $wallTempDir -Force | Out-Null
try {
    $wallZipPath = Join-Path $wallTempDir 'PanDaSys-Wall.zip'
    $wallShaPath = Join-Path $wallTempDir 'PanDaSys-Wall.zip.sha256'
    $wallBaseUrl = "https://github.com/PanDaDaTech/PanDaSys-OSC/releases/download/$wallReleaseTag"
    Invoke-RobustRequest -Uri "$wallBaseUrl/PanDaSys-Wall.zip" -OutFile $wallZipPath
    Invoke-RobustRequest -Uri "$wallBaseUrl/PanDaSys-Wall.zip.sha256" -OutFile $wallShaPath

    $wallExpectedHash = (Get-Content $wallShaPath -Raw).Trim().ToLowerInvariant()
    $wallActualHash = (Get-FileHash -Path $wallZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($wallExpectedHash -ne $wallActualHash) {
        throw "Wall package SHA256 mismatch! Expected: $wallExpectedHash, Actual: $wallActualHash"
    }

    $wallExtractDir = Join-Path $wallTempDir 'extracted'
    Expand-Archive -Path $wallZipPath -DestinationPath $wallExtractDir -Force
    foreach ($wallBin in @('Wall.exe', 'Wall64.exe')) {
        $srcBin = Join-Path $wallExtractDir $wallBin
        if (-not (Test-Path $srcBin)) {
            throw "Wall release package missing $wallBin"
        }
        Copy-Item -Path $srcBin -Destination (Join-Path 'osc\apifiles' $wallBin) -Force
    }

    # 复核下载成品的 PE 子系统版本与 XP 导入表（GitHub Runner 自带 Python）
    $pythonExe = Get-Command python -ErrorAction SilentlyContinue
    if ($pythonExe) {
        & python (Join-Path $PSScriptRoot 'wall\tools\check_pe.py') (Join-Path $PSScriptRoot 'osc\apifiles\Wall.exe') --expect-machine x86
        if ($LASTEXITCODE -ne 0) { throw "Wall.exe (x86) PE compatibility audit failed." }
        & python (Join-Path $PSScriptRoot 'wall\tools\check_pe.py') (Join-Path $PSScriptRoot 'osc\apifiles\Wall64.exe') --expect-machine x64
        if ($LASTEXITCODE -ne 0) { throw "Wall64.exe (x64) PE compatibility audit failed." }
    }
}
finally {
    Remove-Item -Path $wallTempDir -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Host -ForegroundColor Green "PanDaSys Wall ($wallReleaseTag) ready in osc\apifiles."
& "$nsisDir\makensis.exe" /V4 /DCUSTOM_VERSION=$env:GITHUB_WORKFLOW_VERSION "osc.nsi" || exit 1

$env:GITHUB_WORKFLOW_VERSION | Out-File -FilePath "osc.exe.ver"
(Get-FileHash -Path "osc.exe" -Algorithm SHA256).Hash | Out-File -FilePath "osc.exe.sha256"
(Get-FileHash -Path "osc.exe" -Algorithm MD5).Hash | Out-File -FilePath "osc.exe.md5"