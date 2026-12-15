# Builds out\roomcrow-screen.apk with plain SDK tools (no Gradle). Usage: powershell -File build.ps1
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { 'C:\Users\slymn\AppData\Local\Android\Sdk' }
$bt = Join-Path $sdk 'build-tools\34.0.0'
$jar = Join-Path $sdk 'platforms\android-34\android.jar'
$versionName = '1.1.0'; $versionCode = 6

# JDK discovery
$jdk = $env:JAVA_HOME
if (-not $jdk -or -not (Test-Path "$jdk\bin\javac.exe")) {
    $jdk = $null
    $c = Get-Command javac -ErrorAction SilentlyContinue
    if ($c) { $jdk = Split-Path (Split-Path $c.Source) }
    else {
        $jdk = Get-ChildItem 'C:\Program Files\Android', 'C:\Program Files\Java', 'C:\Program Files\Eclipse Adoptium', 'C:\Users\slymn\AppData\Local\Android' -Recurse -Filter javac.exe -ErrorAction SilentlyContinue |
            Select-Object -First 1 | ForEach-Object { Split-Path (Split-Path $_.FullName) }
    }
}
if (-not $jdk) { throw 'No JDK with javac found. Set JAVA_HOME.' }
$env:JAVA_HOME = $jdk
$env:PATH = "$jdk\bin;$env:PATH"

function Run($exe, $argList) {
    & $exe @argList
    if ($LASTEXITCODE -ne 0) { throw "$exe failed ($LASTEXITCODE)" }
}

$out = Join-Path $root 'out'
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory "$out\gen", "$out\classes", "$out\dex" | Out-Null

# 1. resources
Run "$bt\aapt2.exe" @('compile', '--dir', "$root\res", '-o', "$out\res.zip")
Run "$bt\aapt2.exe" @('link', '-o', "$out\base.apk", '-I', $jar, '--manifest', "$root\AndroidManifest.xml",
    '--min-sdk-version', '24', '--target-sdk-version', '34', '--version-name', $versionName,
    '--version-code', "$versionCode", '--java', "$out\gen", "$out\res.zip")

# 2. java
$srcs = Get-ChildItem "$root\src", "$out\gen" -Recurse -Filter *.java | ForEach-Object { $_.FullName }
Run "$jdk\bin\javac.exe" (@('--release', '8', '-classpath', $jar, '-d', "$out\classes") + $srcs)

# 3. dex (SDK d8 8.2 crashes on JDK 21's MethodParameters attribute, so strip it first)
Run "$jdk\bin\java.exe" @("$root\tools\StripMethodParams.java", "$out\classes")
$classes = Get-ChildItem "$out\classes" -Recurse -Filter *.class | ForEach-Object { $_.FullName }
Run "$bt\d8.bat" (@('--lib', $jar, '--min-api', '24', '--release', '--output', "$out\dex") + $classes)

# 4. add dex to apk
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::Open("$out\base.apk", 'Update')
[void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, "$out\dex\classes.dex", 'classes.dex')
$zip.Dispose()

# 5. align + sign
Run "$bt\zipalign.exe" @('-f', '4', "$out\base.apk", "$out\aligned.apk")
if ($env:ROOMCROW_KEYSTORE) {
    $ks = $env:ROOMCROW_KEYSTORE; $pass = $env:ROOMCROW_KS_PASS
} else {
    $ks = "$root\roomcrow-release.jks"; $pf = "$root\.keystore-pass"
    if (-not (Test-Path $ks)) {
        $pass = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 24 | ForEach-Object { [char]$_ })
        Run "$jdk\bin\keytool.exe" @('-genkeypair', '-keystore', $ks, '-alias', 'roomcrow', '-keyalg', 'RSA', '-keysize', '2048',
            '-validity', '10000', '-storepass', $pass, '-keypass', $pass, '-dname', 'CN=Roomcrow Screen')
        [IO.File]::WriteAllText($pf, $pass)
    }
    $pass = (Get-Content $pf -Raw).Trim()
}
$apk = "$out\roomcrow-screen.apk"
$env:RC_PASS = $pass
Run "$bt\apksigner.bat" @('sign', '--ks', $ks, '--ks-key-alias', $(if ($env:ROOMCROW_KS_ALIAS) { $env:ROOMCROW_KS_ALIAS } else { 'roomcrow' }), '--ks-pass', 'env:RC_PASS', '--out', $apk, "$out\aligned.apk")
Remove-Item Env:\RC_PASS
Remove-Item "$out\base.apk", "$out\aligned.apk", "$out\res.zip" -Force
Write-Host "OK: $apk ($([math]::Round((Get-Item $apk).Length/1KB)) KB)"
