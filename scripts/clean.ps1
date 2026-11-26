param([switch]$Deep, [switch]$WhatIf)
$ErrorActionPreference = 'Stop'
$staRoot = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot)).TrimEnd('\','/')
if (-not (Test-Path -LiteralPath (Join-Path $staRoot 'windows\package.json'))) {
    throw 'Project root not recognized. Run Clean.bat from the STA-Edge project.'
}
$staTargets = @(
    'output', 'dist', 'node_modules', 'target', 'coverage',
    'windows\node_modules', 'windows\dist', 'windows\coverage',
    'windows\tsconfig.tsbuildinfo', 'windows\src-tauri\target',
    'windows\src-tauri\gen\schemas',
    'apk\node_modules', 'apk\dist', 'apk\src-tauri\target',
    'apk\src-tauri\gen\schemas',
    'apk\src-tauri\gen\android\.gradle',
    'apk\src-tauri\gen\android\.kotlin',
    'apk\src-tauri\gen\android\.tauri',
    'apk\src-tauri\gen\android\build',
    'apk\src-tauri\gen\android\app\build',
    'apk\src-tauri\gen\android\app\.cxx',
    'apk\src-tauri\gen\android\app\src\main\jniLibs',
    'apk\src-tauri\gen\android\buildSrc\build',
    'apk\src-tauri\gen\android\buildSrc\.gradle',
    'apk\src-tauri\gen\android\buildSrc\.kotlin',
    'plugins\sta-mobile\target', 'plugins\sta-mobile\android\build',
    'plugins\sta-mobile\android\.gradle'
)
if ($Deep) { $staTargets += @('.tools', '.xwin-cache') }

# Check every path and ancestor before recursive deletion. Never follow a junction
# or symlink out of the project, including one nested inside a build directory.
function Assert-StaCleanPath([string]$Path) {
    $staAbsolute = [IO.Path]::GetFullPath($Path)
    if (-not $staAbsolute.StartsWith($staRoot + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw "Refusing path outside project: $staAbsolute"
    }
    $staCursor = $staAbsolute
    while ($staCursor -and $staCursor -ne $staRoot) {
        if (Test-Path -LiteralPath $staCursor) {
            $staItem = Get-Item -LiteralPath $staCursor -Force
            if ($staItem.Attributes -band [IO.FileAttributes]::ReparsePoint) {
                throw "Refusing linked path; remove the link manually first: $staCursor"
            }
        }
        $staCursor = Split-Path -Parent $staCursor
    }
}

$staBuildLock = $null
try {
    if (-not $WhatIf) {
        . (Join-Path $PSScriptRoot 'build-lock.ps1')
        $staBuildLock = Enter-StaBuildLock $staRoot
    }
    $staExisting = @()
    foreach ($staRelative in $staTargets) {
        $staPath = Join-Path $staRoot $staRelative
        Assert-StaCleanPath $staPath
        if (Test-Path -LiteralPath $staPath) {
            if (-not $WhatIf) {
                foreach ($staChild in (Get-ChildItem -LiteralPath $staPath -Force -Recurse)) {
                    if ($staChild.Attributes -band [IO.FileAttributes]::ReparsePoint) {
                        throw "Refusing nested link; remove the link manually first: $($staChild.FullName)"
                    }
                }
            }
            $staExisting += $staPath
        }
    }
    # Preflight all targets before deleting any, so a linked path cannot cause
    # a partially completed cleanup followed by an avoidable validation failure.
    foreach ($staPath in $staExisting) {
        if ($WhatIf) { Write-Host "Would remove: $staPath" }
        else {
            Assert-StaCleanPath $staPath
            Write-Host "Removing: $staPath"
            Remove-Item -LiteralPath $staPath -Recurse -Force
        }
    }
    Write-Host 'Done. Source, Git, logos, version files and .private-signing are preserved.'
    Write-Host 'Run install-package.bat to restore tools after Deep clean. Builds also prepare missing tools automatically.'
} finally {
    if ($staBuildLock) { Exit-StaBuildLock $staBuildLock }
}
