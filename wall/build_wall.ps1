#Requires -Version 7
<#
.SYNOPSIS
    Builds the native PanDaSys deployment background (Wall.exe x86 and Wall64.exe x64)
    for Windows XP SP3 / XP x64 through Windows 11 using YY-Thunks and VC-LTL.

.DESCRIPTION
    Designed to run on GitHub Actions (or a dev machine with VS 2019/2022 installed).
    Downloads pinned YY-Thunks / VC-LTL NuGet packages into .deps/ when missing,
    compiles both architectures with static CRT (/MT), audits PE headers and import
    tables via tools/check_pe.py, and copies results into osc/apifiles and wall/dist.
#>
param(
    [string]$Version = '1.0.0.0'
)
$ErrorActionPreference = 'Stop'

$WallDir = $PSScriptRoot
$RepoRoot = Split-Path $WallDir -Parent
$DepsRoot = Join-Path $RepoRoot '.deps'

$YyVersion = '1.2.3'
$LtlVersion = '5.3.1'

function Invoke-WithRetry {
    param(
        [string]$Uri,
        [string]$OutFile
    )
    for ($i = 1; $i -le 3; $i++) {
        try {
            Invoke-WebRequest -Uri $Uri -OutFile $OutFile -TimeoutSec 120
            return
        }
        catch {
            if ($i -eq 3) { throw }
            Write-Warning "Download failed ($i/3): $Uri -> $($_.Exception.Message). Retrying..."
            Start-Sleep -Seconds 3
        }
    }
}

function Expand-NuGetPackage {
    param(
        [string]$PackageId,
        [string]$Version,
        [string]$DestDir,
        [string]$RequiredRelativeFile
    )
    $required = Join-Path $DestDir $RequiredRelativeFile
    if (Test-Path -LiteralPath $required) {
        Write-Host "[deps] $PackageId $Version already present."
        return
    }
    New-Item -ItemType Directory -Force -Path $DepsRoot | Out-Null
    $zipPath = Join-Path $DepsRoot ("$PackageId-$Version.zip")
    $url = "https://api.nuget.org/v3-flatcontainer/$PackageId/$Version/$PackageId.$Version.nupkg"
    Write-Host "[deps] Downloading $url ..."
    Invoke-WithRetry -Uri $url -OutFile $zipPath
    if (Test-Path -LiteralPath $DestDir) {
        Remove-Item -LiteralPath $DestDir -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $DestDir | Out-Null
    Expand-Archive -LiteralPath $zipPath -DestinationPath $DestDir -Force
    Remove-Item -LiteralPath $zipPath -Force -ErrorAction SilentlyContinue
    if (-not (Test-Path -LiteralPath $required)) {
        throw "Expected file not found after extracting ${PackageId}: $required"
    }
}

# 1. Dependencies (YY-Thunks + VC-LTL)
Expand-NuGetPackage -PackageId 'yy-thunks' -Version $YyVersion `
    -DestDir (Join-Path $DepsRoot 'YY-Thunks') `
    -RequiredRelativeFile 'build\native\objs\x86\YY_Thunks_for_WinXP.obj'
Expand-NuGetPackage -PackageId 'vc-ltl' -Version $LtlVersion `
    -DestDir (Join-Path $DepsRoot 'VC-LTL') `
    -RequiredRelativeFile 'build\native\TargetPlatform\5.1.2600.0\lib\Win32\libucrt.lib'

# 2. Visual Studio toolchain
$vsWhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path -LiteralPath $vsWhere)) {
    $vsWhere = Join-Path $env:ProgramFiles 'Microsoft Visual Studio\Installer\vswhere.exe'
}
if (-not (Test-Path -LiteralPath $vsWhere)) {
    throw 'vswhere.exe not found. Please install Visual Studio 2022 with MSVC v143 x86/x64.'
}
$vsPath = & $vsWhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1
if (-not $vsPath) {
    throw 'Visual Studio with MSVC v143 (x86/x64) not found via vswhere.'
}
$vsDevCmd = Join-Path $vsPath 'Common7\Tools\VsDevCmd.bat'
if (-not (Test-Path -LiteralPath $vsDevCmd)) {
    throw "VsDevCmd.bat not found: $vsDevCmd"
}
Write-Host "Using Visual Studio: $vsPath"

# Python for PE import audit
$pythonCmd = Get-Command python -ErrorAction SilentlyContinue
if (-not $pythonCmd) { throw 'python not found in PATH (required for PE import audit).' }

# Version header (4 numeric parts)
$parts = @($Version.Split('.') | ForEach-Object { [int]$_ })
while ($parts.Count -lt 4) { $parts += 0 }
$parts = $parts[0..3]
$numsText = $parts -join ', '
$verText = $parts -join '.'
$includeDir = Join-Path $WallDir 'build\include'
New-Item -ItemType Directory -Force -Path $includeDir | Out-Null
$headerContent = "#ifndef WALL_BUILD_INFO_H`r`n#define WALL_BUILD_INFO_H`r`n#define WALL_VER_NUMS $numsText`r`n#define WALL_VER_TEXT `"$verText`"`r`n#endif`r`n"
[System.IO.File]::WriteAllText((Join-Path $includeDir 'wall_build_info.h'), $headerContent, [System.Text.Encoding]::ASCII)

$ltlBase = Join-Path $DepsRoot 'VC-LTL\build\native\TargetPlatform'
$archConfigs = @(
    @{
        Arch = 'x86'; OutName = 'Wall.exe'; StandaloneName = 'Wall_x86.exe'
        Subsys = '5.01'; WinNT = '0x0501'
        LtlVer = '5.1.2600.0'; LtlLibSub = 'lib\Win32'
    },
    @{
        Arch = 'x64'; OutName = 'Wall64.exe'; StandaloneName = 'Wall64.exe'
        Subsys = '5.02'; WinNT = '0x0502'
        LtlVer = '5.2.3790.0'; LtlLibSub = 'lib\x64'
    }
)

$distDir = Join-Path $WallDir 'dist'
New-Item -ItemType Directory -Force -Path $distDir | Out-Null

foreach ($cfg in $archConfigs) {
    $arch = $cfg.Arch
    $targetDir = Join-Path $WallDir "build\$arch"
    New-Item -ItemType Directory -Force -Path $targetDir | Out-Null

    $yyObj = Join-Path $DepsRoot "YY-Thunks\build\native\objs\$arch\YY_Thunks_for_WinXP.obj"
    if (-not (Test-Path -LiteralPath $yyObj)) { throw "YY-Thunks obj missing: $yyObj" }

    $inc1 = Join-Path $ltlBase 'header'
    $inc2 = Join-Path $ltlBase "$($cfg.LtlVer)\header"
    $libDir = Join-Path $ltlBase "$($cfg.LtlVer)\$($cfg.LtlLibSub)"
    if (-not (Test-Path -LiteralPath $libDir)) { throw "VC-LTL lib dir missing: $libDir" }

    $outExe = Join-Path $targetDir $cfg.OutName
    $objFile = Join-Path $targetDir 'wall.obj'
    $resFile = Join-Path $targetDir 'wall.res'
    $cmdFile = Join-Path $targetDir 'compile.cmd'

    $cmdLines = @(
        '@echo off',
        'setlocal',
        "call `"$vsDevCmd`" -arch=$arch -host_arch=x64",
        'if errorlevel 1 exit /b 1',
        "set `"INCLUDE=$inc1;$inc2;%INCLUDE%`"",
        "set `"ExternalIncludePath=$inc1;$inc2;%ExternalIncludePath%`"",
        "set `"VC_IncludePath=$inc1;$inc2;%VC_IncludePath%`"",
        "set `"LIB=$libDir;%LIB%`"",
        "pushd `"$WallDir`"",
        "rc /nologo /c65001 /i `"$WallDir`" /i `"$includeDir`" /fo `"$resFile`" wall.rc",
        'if errorlevel 1 exit /b 1',
        "cl /nologo /utf-8 /std:c++17 /DUNICODE /D_UNICODE /O2 /MT /D_HAS_EXCEPTIONS=0 /GR- /d2FH4- /W3 /D_WIN32_WINNT=$($cfg.WinNT) /DWINVER=$($cfg.WinNT) /I`"$WallDir`" /c `"$WallDir\wall.cpp`" /Fo`"$objFile`"",
        'if errorlevel 1 exit /b 1',
        "link /NOLOGO /INCREMENTAL:NO /OPT:REF /OPT:ICF /OUT:`"$outExe`" /SUBSYSTEM:WINDOWS,$($cfg.Subsys) /MANIFEST:NO /CETCOMPAT:NO `"$objFile`" `"$resFile`" `"$yyObj`" gdiplus.lib ole32.lib shell32.lib user32.lib gdi32.lib advapi32.lib kernel32.lib",
        'if errorlevel 1 exit /b 1',
        'popd',
        'endlocal',
        'exit /b 0'
    )
    $cmdText = ($cmdLines -join "`r`n") + "`r`n"
    [System.IO.File]::WriteAllText($cmdFile, $cmdText, [System.Text.Encoding]::ASCII)

    Write-Host "=== Building Wall ($arch, subsystem $($cfg.Subsys)) ==="
    & $env:ComSpec /d /c $cmdFile
    if ($LASTEXITCODE -ne 0) {
        throw "Build failed for $arch with exit code $LASTEXITCODE (see $cmdFile)."
    }
    if (-not (Test-Path -LiteralPath $outExe)) {
        throw "Linker reported success but output missing: $outExe"
    }

    & python $wallDir\tools\check_pe.py $outExe --expect-machine $arch
    if ($LASTEXITCODE -ne 0) {
        throw "PE compatibility audit failed for $arch."
    }

    # Place into NSIS payload directory and standalone dist folder.
    Copy-Item -LiteralPath $outExe -Destination (Join-Path $RepoRoot "osc\apifiles\$($cfg.OutName)") -Force
    Copy-Item -LiteralPath $outExe -Destination (Join-Path $distDir $cfg.StandaloneName) -Force
    Write-Host ("Built {0}: {1:N0} KiB" -f $cfg.OutName, ((Get-Item $outExe).Length / 1KB))
}
