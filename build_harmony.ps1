# Builds the HarmonyOS app (phones, tablets and computers in one package), unsigned:
#   dist/Lumi-HarmonyOS-<version>-unsigned.hap
# Needs Rust (rustup) and DevEco Studio or HarmonyOS's Command Line Tools; works on Windows, macOS
# and Linux. How to sign and install it: harmony/README.md.
#   pwsh ./build_harmony.ps1 -Model path/to/common_old.onnx [-DevEco D:\DevEco Studio] [-CoreOnly] [-Emulator]
param(
    [string]$Model = '',
    # the folder of DevEco Studio or of the Command Line Tools
    [string]$DevEco = $env:LUMI_DEVECO,
    # only the core and the resources: then build, sign and run from DevEco Studio
    [switch]$CoreOnly,
    # a debug build that also runs in the emulator of an x86 computer
    [switch]$Emulator,
    # hvigor refuses a path with other characters than letters, digits and - _ . ( ) @ and spaces (it
    # sees through folder links): the app is then copied here and built here
    [string]$WorkDir = $(if ($env:LUMI_HARMONY_WORK) { $env:LUMI_HARMONY_WORK } else { Join-Path ([IO.Path]::GetTempPath()) 'lumi-harmony' })
)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$rust = Join-Path $root 'rust'
$app = Join-Path $root 'harmony'
$onWindows = $env:OS -eq 'Windows_NT'

function Invoke-Tool([string]$what, [scriptblock]$run) {
    & $run
    if ($LASTEXITCODE -ne 0) { throw "$what failed ($LASTEXITCODE)" }
}

$toml = Get-Content (Join-Path $rust 'Cargo.toml') -Raw -Encoding UTF8
if ($toml -notmatch '(?m)^version = "([^"]+)"') { throw 'No version in rust/Cargo.toml' }
$version = $Matches[1]
$appJson = Get-Content (Join-Path $app 'AppScope/app.json5') -Raw -Encoding UTF8
if ($appJson -notmatch [regex]::Escape("`"versionName`": `"$version`"")) { throw "AppScope/app.json5 does not say $version" }

# ---- the SDK: its clang compiles the C parts of the core
$native = @()
if ($env:OHOS_NDK_HOME) { $native += (Join-Path $env:OHOS_NDK_HOME 'native'), $env:OHOS_NDK_HOME }
if ($DevEco) { $native += Join-Path $DevEco 'sdk/default/openharmony/native' }
$native = $native | Where-Object { Test-Path (Join-Path $_ 'llvm/bin') } | Select-Object -First 1
if (-not $native) { throw 'HarmonyOS SDK not found: pass -DevEco <the folder of DevEco Studio>' }
$native = (Resolve-Path $native).Path -replace '\\', '/'
$exe = if ($onWindows) { '.exe' } else { '' }

# ---- the core, as a static library for each processor
$targets = @(@{ rust = 'aarch64-unknown-linux-ohos'; clang = 'aarch64-linux-ohos'; abi = 'arm64-v8a' })
if ($Emulator) { $targets += @{ rust = 'x86_64-unknown-linux-ohos'; clang = 'x86_64-linux-ohos'; abi = 'x86_64' } }
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$env:CC_SHELL_ESCAPED_FLAGS = '1'
$oldFlags = $env:RUSTFLAGS
$env:RUSTFLAGS = $null
try {
    foreach ($t in $targets) {
        Invoke-Tool 'rustup' { rustup target add $t.rust }
        $key = $t.rust -replace '-', '_'
        Set-Item "env:CC_$key" "$native/llvm/bin/clang$exe"
        Set-Item "env:AR_$key" "$native/llvm/bin/llvm-ar$exe"
        Set-Item "env:CFLAGS_$key" "--target=$($t.clang) --sysroot='$native/sysroot' -D__MUSL__"
        # xxt-android, which the core is made from, also builds a shared library: it needs the SDK's linker
        Set-Item "env:CARGO_TARGET_$($key.ToUpper())_LINKER" "$native/llvm/bin/clang$exe"
        $env:CARGO_ENCODED_RUSTFLAGS = @(
            "--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$rust=xxtplus",
            "-Clink-arg=--target=$($t.clang)", "-Clink-arg=--sysroot=$native/sysroot", '-Clink-arg=-fuse-ld=lld'
        ) -join [char]0x1f
        $cargo = @('build', '-p', 'xxt-ffi', '--release', '--target', $t.rust, '--manifest-path', "$rust/Cargo.toml")
        if ($env:LUMI_HARMONY_DEBUG_CORE -eq '1') { $env:CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS = 'true' }
        # promo videos only: the made-up run instead of a real one (never for a package anyone installs)
        if ($env:LUMI_HARMONY_PROMO -eq '1') {
            if (-not $Emulator) { throw 'LUMI_HARMONY_PROMO is for the emulator build only' }
            $cargo += '--features', 'promo'
        }
        Invoke-Tool 'cargo' { cargo @cargo }
        $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $rust 'target' }
        $to = New-Item -ItemType Directory -Force (Join-Path $app "entry/rust/$($t.abi)")
        Copy-Item (Join-Path $targetDir "$($t.rust)/release/liblumi_core.a") $to -Force
    }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $null
    $env:RUSTFLAGS = $oldFlags
}

# ---- the files the app carries
if (-not $Model) { $Model = Join-Path $root '.venv/Lib/site-packages/ddddocr/common_old.onnx' }
if (-not (Test-Path $Model)) { throw 'captcha model not found: pass -Model path/to/common_old.onnx (requirements-dev.txt)' }
$raw = Join-Path $app 'entry/src/main/resources/rawfile'
New-Item -ItemType Directory -Force (Join-Path $raw 'ocr') | Out-Null
Copy-Item (Join-Path $root 'config_template.ini') $raw -Force
$python = Join-Path $root '.venv/Scripts/python.exe'
if (-not (Test-Path $python)) { $python = if ($onWindows) { 'python' } else { 'python3' } }
$pack = 'import lzma,sys; open(sys.argv[2],"wb").write(lzma.compress(open(sys.argv[1],"rb").read(), preset=9|lzma.PRESET_EXTREME))'
if ($onWindows -and $PSVersionTable.PSVersion.Major -lt 7) { $pack = $pack -replace '"', '\"' }
Invoke-Tool 'packing the captcha model' { & $python -c $pack $Model (Join-Path $raw 'ocr/common_old.onnx.xz') }
if ($CoreOnly) {
    Write-Host "Ready: open $app in DevEco Studio."
    return
}

# ---- the app
if ($onWindows -and $app -match '[^A-Za-z0-9_.()@ :\\-]') {
    # the same layout: the C++ part takes its header from rust/crates/xxt-ffi/include
    $robocopy = Join-Path $env:SystemRoot 'System32\robocopy.exe'
    $staged = Join-Path $WorkDir 'harmony'
    & $robocopy $app $staged /MIR /XD .hvigor .cxx build oh_modules .idea /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "copying the app failed ($LASTEXITCODE)" }
    & $robocopy (Join-Path $rust 'crates/xxt-ffi/include') (Join-Path $WorkDir 'rust/crates/xxt-ffi/include') /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "copying the header failed ($LASTEXITCODE)" }
    $app = $staged
}
if ($DevEco) {
    if (-not $env:DEVECO_SDK_HOME) { $env:DEVECO_SDK_HOME = Join-Path $DevEco 'sdk' }
    $tools = @('tools/ohpm/bin', 'tools/hvigor/bin', 'tools/node', 'jbr/bin', 'bin') | ForEach-Object { Join-Path $DevEco $_ } | Where-Object { Test-Path $_ }
    $env:PATH = ($tools + $env:PATH) -join [IO.Path]::PathSeparator
} elseif (-not $env:DEVECO_SDK_HOME -and $env:HOS_SDK_HOME) {
    $env:DEVECO_SDK_HOME = $env:HOS_SDK_HOME
}
$profileFile = Join-Path $app 'entry/build-profile.json5'
$profileText = [IO.File]::ReadAllText($profileFile)
$mode = if ($Emulator) { 'debug' } else { 'release' }
Push-Location $app
try {
    if ($Emulator) {
        [IO.File]::WriteAllText($profileFile, $profileText.Replace('"abiFilters": ["arm64-v8a"]', '"abiFilters": ["arm64-v8a", "x86_64"]'))
    }
    Invoke-Tool 'ohpm' { ohpm install --all }
    Invoke-Tool 'hvigor' { hvigorw assembleHap --mode module -p product=default -p "buildMode=$mode" --no-daemon }
} finally {
    Pop-Location
    [IO.File]::WriteAllText($profileFile, $profileText)
}
$hap = Get-ChildItem (Join-Path $app 'entry/build/default/outputs/default') -Filter '*-unsigned.hap' | Select-Object -First 1
if (-not $hap) { throw 'hvigor made no unsigned .hap' }
$dist = New-Item -ItemType Directory -Force (Join-Path $root 'dist')
$out = Join-Path $dist "Lumi-HarmonyOS-$version$(if ($Emulator) { '-emulator' })-unsigned.hap"
Copy-Item $hap.FullName $out -Force
Get-Item $out | Select-Object Name, Length
