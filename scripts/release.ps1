#Requires -Version 5.1
[CmdletBinding()]
param(
    [switch]$Installer,
    [switch]$Rebuild,
    [switch]$Launch
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$config = Get-Content -LiteralPath (Join-Path $root 'src-tauri\tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$appName = $config.productName
$out = Join-Path $root "release\$appName"
$exe = Join-Path $out "$appName.exe"

function Get-DesktopAppWindow {
    $session = (Get-Process -Id $PID).SessionId
    Get-Process -Name $appName -ErrorAction SilentlyContinue |
        Where-Object { $_.SessionId -eq $session } |
        Select-Object -First 1
}

function Start-DesktopApp {
    $running = Get-DesktopAppWindow
    if ($running) {
        if ($running.MainWindowHandle -eq 0) { throw "进程 $($running.Id) 尚未显示窗口或正在退出，请稍后重试。" }
        $null = (New-Object -ComObject WScript.Shell).AppActivate($running.Id)
        return
    }
    $app = Start-Process -FilePath $exe -WorkingDirectory $out -PassThru
    for ($i = 0; $i -lt 80; $i++) {
        Start-Sleep -Milliseconds 150
        $app.Refresh()
        if ($app.HasExited) { throw "启动失败，程序已退出。退出码 $($app.ExitCode)" }
        if ($app.MainWindowHandle -ne 0) { return }
    }
    throw "进程 $($app.Id) 已启动，但未检测到窗口，请检查程序状态。"
}

function Build-DesktopApp {
    $env:Path = "$HOME\.cargo\bin;$env:Path"
    foreach ($tool in 'node.exe','cargo.exe') {
        if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
            throw "缺少 $tool，请检查 Node.js 和 Rust 环境。"
        }
    }
    # Tauri 也会调用 pnpm build，仅在本次构建中优先使用项目指定的版本。
    if (Get-Command corepack.cmd -ErrorAction SilentlyContinue) {
        $shims = New-Item -ItemType Directory -Force -Path (Join-Path $root '.tools\corepack')
        & corepack.cmd enable --install-directory $shims.FullName pnpm
        if ($LASTEXITCODE -ne 0) { throw '无法创建项目本地的 pnpm 启动脚本。' }
        $env:Path = "$($shims.FullName);$env:Path"
    }
    if (-not (Get-Command pnpm.cmd -ErrorAction SilentlyContinue)) {
        throw '缺少 pnpm，请安装 Corepack 或 pnpm 10。'
    }
    $pnpmVersion = & pnpm.cmd --version
    if ($LASTEXITCODE -ne 0) { throw '无法启动 pnpm，请检查上方错误。' }
    if ($pnpmVersion -notmatch '^10\.') {
        throw "当前 pnpm 版本为 $pnpmVersion，项目需要 pnpm 10。请安装 Corepack 或 pnpm 10，无需重新生成锁文件。"
    }
    Write-Host "正在使用 pnpm $pnpmVersion"
    if (-not (Test-Path -LiteralPath 'node_modules\.bin\tauri.cmd')) {
        & pnpm.cmd install --frozen-lockfile
        if ($LASTEXITCODE -ne 0) { throw '前端依赖安装失败。' }
    }
    $env:CARGO_TARGET_DIR = Join-Path $root 'src-tauri\target'
    if ($Rebuild) {
        Write-Host '正在清理当前应用的 Release 编译缓存，保留第三方依赖...'
        & cargo.exe clean --manifest-path .\src-tauri\Cargo.toml --release --package $appName
        if ($LASTEXITCODE -ne 0) { throw '清理应用编译缓存失败。' }
    }
    & pnpm.cmd tauri build --no-bundle
    if ($LASTEXITCODE -ne 0) { throw '应用编译失败，未启动旧版本。' }
}

$originalPath = $env:Path
Push-Location -LiteralPath $root
try {
    if ($Launch -and -not $Rebuild -and (Test-Path -LiteralPath $exe -PathType Leaf)) {
        Start-DesktopApp
        return
    }

    Build-DesktopApp
    $compiled = Join-Path $root "src-tauri\target\release\$appName.exe"
    if (-not (Test-Path -LiteralPath $compiled -PathType Leaf)) { throw '未找到新编译的 EXE。' }

    # Only restart this checkout's portable app, and only after a successful build.
    $running = Get-DesktopAppWindow
    if ($Launch -and $running) {
        if ($running.Path -ne $exe) {
            throw "另一个目录的 $appName 正在运行。请关闭该窗口后重试。"
        }
        Write-Host '编译成功，正在正常关闭旧窗口...'
        if ($running.MainWindowHandle -ne 0 -and -not $running.CloseMainWindow()) {
            throw '无法关闭旧窗口，请先关闭弹窗并保存设置。'
        }
        if (-not $running.WaitForExit(30000)) {
            throw "旧进程 $($running.Id) 尚未退出，保留原程序。请检查运行状态后重试。"
        }
    }

    $null = New-Item -ItemType Directory -Force -Path $out
    $portable = $out
    if (-not $Launch -and $running -and $running.Path -eq $exe) {
        # The running EXE is locked. Package from a separate folder without stopping it.
        $portable = Join-Path $root 'src-tauri\target\portable'
        $null = New-Item -ItemType Directory -Force -Path $portable
        Write-Host '便携版正在使用，保留当前版本。将从新编译的文件生成发布包。'
    }
    Copy-Item -LiteralPath $compiled -Destination "$portable\$appName.exe" -Force
    Copy-Item -LiteralPath 'LICENSE' -Destination "$portable\LICENSE.txt" -Force
    Copy-Item -LiteralPath 'docs\使用说明.md' -Destination $portable -Force

    if ($Launch) {
        Start-DesktopApp
        return
    }

    $version = $config.version
    $base = Join-Path $root "release\$appName-$version-x64"
    # Only ship the application and its documentation, even if users add local tools.
    Compress-Archive -LiteralPath "$portable\$appName.exe","$portable\LICENSE.txt","$portable\使用说明.md" -DestinationPath "$base.zip" -Force
    Write-Host "便携压缩包已生成  $base.zip"
    if ($Installer) {
        & pnpm.cmd tauri bundle --bundles nsis
        if ($LASTEXITCODE -ne 0) { throw 'NSIS 安装包构建失败。' }
        $setup = "src-tauri\target\release\bundle\nsis\${appName}_$($version)_x64-setup.exe"
        Copy-Item -LiteralPath $setup -Destination "$base-setup.exe" -Force
        Write-Host "安装包已生成  $base-setup.exe"
    }
} finally {
    $env:Path = $originalPath
    Pop-Location
}
