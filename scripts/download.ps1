# Stream binary downloads without the Windows PowerShell HTML parser or its
# per-buffer progress overhead. Text updates remain visible in build transcripts.
function Invoke-StaDownload([string]$Url, [string]$Destination) {
    if (-not $Url.StartsWith('https://', [StringComparison]::OrdinalIgnoreCase)) { throw 'Downloads require HTTPS.' }
    New-Item -ItemType Directory -Path (Split-Path -Parent $Destination) -Force | Out-Null
    Write-Host "Connecting: $Url"
    $staRequest=[Net.HttpWebRequest]::Create($Url)
    $staRequest.UserAgent='STA-Proxy-Manager-SSL-PackageInstaller'
    $staRequest.Timeout=30000
    $staRequest.ReadWriteTimeout=60000
    $staResponse=$null
    $staInput=$null
    $staOutput=$null
    try {
        $staResponse=$staRequest.GetResponse()
        if ($staResponse.ResponseUri.Scheme -ne 'https') { throw 'Download redirected to an insecure URL.' }
        $staTotal=$staResponse.ContentLength
        $staInput=$staResponse.GetResponseStream()
        $staOutput=[IO.File]::Open($Destination,[IO.FileMode]::Create,[IO.FileAccess]::Write,[IO.FileShare]::Read)
        $staBuffer=New-Object byte[] (1024*1024)
        $staClock=[Diagnostics.Stopwatch]::StartNew()
        $staReceived=[long]0
        $staPreviousBytes=[long]0
        $staPreviousSeconds=0.0
        Write-Host "Downloading $([IO.Path]::GetFileName($Destination)) | total: $(if($staTotal -ge 0){'{0:N1} MiB' -f ($staTotal/1MB)}else{'unknown'})"
        while (($staRead=$staInput.Read($staBuffer,0,$staBuffer.Length)) -gt 0) {
            $staOutput.Write($staBuffer,0,$staRead)
            $staReceived+=$staRead
            $staSeconds=$staClock.Elapsed.TotalSeconds
            if ($staSeconds-$staPreviousSeconds -ge 2) {
                $staSpeed=($staReceived-$staPreviousBytes)/($staSeconds-$staPreviousSeconds)
                $staStatus=if($staTotal -gt 0){'{0:N1}% | {1:N1}/{2:N1} MiB' -f (100*$staReceived/$staTotal),($staReceived/1MB),($staTotal/1MB)}else{'{0:N1} MiB (total unknown)' -f ($staReceived/1MB)}
                $staEta=if($staTotal -gt 0 -and $staSpeed -gt 0){[TimeSpan]::FromSeconds([Math]::Max(0,($staTotal-$staReceived)/$staSpeed)).ToString('hh\:mm\:ss')}else{'unknown'}
                Write-Host ('{0} | {1:N2} MiB/s | ETA {2}' -f $staStatus,($staSpeed/1MB),$staEta)
                $staPreviousBytes=$staReceived
                $staPreviousSeconds=$staSeconds
            }
        }
        if ($staTotal -ge 0 -and $staReceived -ne $staTotal) { throw "Incomplete download: $staReceived / $staTotal bytes." }
        Write-Host ('Download complete: {0:N1} MiB in {1:N1}s. Verifying package next...' -f ($staReceived/1MB),$staClock.Elapsed.TotalSeconds)
    } finally {
        if($staOutput){$staOutput.Dispose()}
        if($staInput){$staInput.Dispose()}
        if($staResponse){$staResponse.Dispose()}
        $staRequest.Abort()
    }
}
