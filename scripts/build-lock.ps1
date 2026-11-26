# Both platforms share windows/node_modules and frontend build state.
# Hold this mutex for the entire build, not just npm ci.
function Enter-StaBuildLock([string]$Root) {
    $staHasher = [Security.Cryptography.SHA256]::Create()
    try {
        $staIdentity = [IO.Path]::GetFullPath($Root).TrimEnd('\','/').ToUpperInvariant()
        $staHash = [BitConverter]::ToString($staHasher.ComputeHash([Text.Encoding]::UTF8.GetBytes($staIdentity))).Replace('-','')
    } finally { $staHasher.Dispose() }
    $staMutex = [Threading.Mutex]::new($false, "Local\STAEdgeBuild-$staHash")
    $staAcquired = $false
    try {
        $staWaitSeconds = 0
        while (-not $staAcquired) {
            try { $staAcquired = $staMutex.WaitOne(1000) }
            catch [Threading.AbandonedMutexException] { $staAcquired = $true }
            if (-not $staAcquired) {
                if ($staWaitSeconds % 15 -eq 0) {
                    Write-Host 'Another Windows/Android build is running. Waiting to protect shared dependencies...'
                }
                $staWaitSeconds++
            }
        }
        return $staMutex
    } finally {
        if (-not $staAcquired) { $staMutex.Dispose() }
    }
}

function Exit-StaBuildLock([Threading.Mutex]$Mutex) {
    if ($Mutex) {
        try { $Mutex.ReleaseMutex() } finally { $Mutex.Dispose() }
    }
}
