$ErrorActionPreference='Stop'
$staRoot=Split-Path -Parent $PSScriptRoot
$staClasses=Join-Path $staRoot '.tools\java-pipe\classes'
$staJar=Join-Path $staRoot '.tools\java-pipe\sta-tcp-pipes.jar'
New-Item -ItemType Directory -Path $staClasses -Force|Out-Null
& (Join-Path $env:JAVA_HOME 'bin\javac.exe') '--add-exports' 'java.base/sun.nio.ch=ALL-UNNAMED' '-d' $staClasses (Join-Path $PSScriptRoot 'java\StaTcpSelectorProvider.java')
if($LASTEXITCODE -ne 0){throw 'Cannot compile the build-only Java TCP pipe provider.'}
& (Join-Path $env:JAVA_HOME 'bin\jar.exe') '--create' '--file' $staJar '-C' $staClasses '.'
if($LASTEXITCODE -ne 0){throw 'Cannot package Java TCP pipe provider.'}
$staJarJava=$staJar.Replace('\','/')
$env:JAVA_TOOL_OPTIONS="$env:JAVA_TOOL_OPTIONS --add-exports=java.base/sun.nio.ch=ALL-UNNAMED -Xbootclasspath/a:`"$staJarJava`" -Djava.nio.channels.spi.SelectorProvider=vn.stacloud.build.StaTcpSelectorProvider"
Write-Host 'Build-only JVM TCP pipes enabled. No system settings were changed.'
