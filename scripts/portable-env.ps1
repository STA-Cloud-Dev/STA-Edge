$ErrorActionPreference = 'Stop'
$staRoot = Split-Path -Parent $PSScriptRoot
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
# Default to one Rust compilation job per two logical CPU processors.
$staCpuThreads=[Environment]::ProcessorCount
if (-not $env:CARGO_BUILD_JOBS) {
    $env:CARGO_BUILD_JOBS=[string][Math]::Max(1,[Math]::Floor($staCpuThreads/2))
    Write-Host "CPU logical processors: $staCpuThreads | Rust parallel build jobs: $env:CARGO_BUILD_JOBS (1 job per 2 threads)"
} else {
    Write-Host "CPU logical processors: $staCpuThreads | Rust parallel build jobs: $env:CARGO_BUILD_JOBS (CARGO_BUILD_JOBS override)"
}
try {
    $staMemory=Get-CimInstance Win32_OperatingSystem
    Write-Host ('Available virtual memory: {0:N1} GiB; free physical memory: {1:N1} GiB' -f ($staMemory.FreeVirtualMemory/1MB),($staMemory.FreePhysicalMemory/1MB))
} catch { Write-Host 'Memory diagnostics unavailable; continuing with configured build jobs.' }
$staLlvm = Join-Path $staRoot '.tools\llvm\bin'
$staSdk = Join-Path $staRoot '.tools\winsdk'
if (Test-Path (Join-Path $staLlvm 'clang-cl.exe')) {
    $env:PATH = "$staLlvm;$env:PATH"
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = Join-Path $staLlvm 'lld-link.exe'
    $env:CC = Join-Path $staLlvm 'clang-cl.exe'
    $env:CXX = $env:CC
    $env:AR = Join-Path $staLlvm 'llvm-lib.exe'
    $staSysroot = Join-Path $staRoot '.tools\windows-sdk'
    $staCrt = Get-ChildItem (Join-Path $staSysroot 'VC\Tools\MSVC') -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1
    $staSdkVersion = Get-ChildItem (Join-Path $staSysroot 'Windows Kits\10\Include') -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1
    if ($staCrt -and $staSdkVersion) {
        $staSdkLib = Join-Path $staSysroot "Windows Kits\10\Lib\$($staSdkVersion.Name)"
        $env:LIB = "$($staCrt.FullName)\lib\x64;$staSdkLib\um\x64;$staSdkLib\ucrt\x64"
        $env:INCLUDE = "$($staCrt.FullName)\include;$($staSdkVersion.FullName)\ucrt;$($staSdkVersion.FullName)\um;$($staSdkVersion.FullName)\shared;$($staSdkVersion.FullName)\winrt"
    } else {
        $env:LIB = "$staSdk\crt\lib\x86_64;$staSdk\sdk\lib\um\x86_64;$staSdk\sdk\lib\ucrt\x86_64"
        $env:INCLUDE = "$staSdk\crt\include;$staSdk\sdk\include\ucrt;$staSdk\sdk\include\um;$staSdk\sdk\include\shared;$staSdk\sdk\include\winrt"
    }
    $staWindowsKit = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $staRc = Get-ChildItem -LiteralPath $staWindowsKit -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending | ForEach-Object { Join-Path $_.FullName 'x64' } | Where-Object { Test-Path (Join-Path $_ 'rc.exe') } | Select-Object -First 1
    if ($staRc) { $env:PATH = "$staRc;$env:PATH" } else { $env:RC = Join-Path $staLlvm 'llvm-rc.exe' }
}
