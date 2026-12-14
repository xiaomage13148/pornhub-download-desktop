# Requires PowerShell 7. Uses only generated files and a local file URI.
#Requires -Version 7.0
param([string]$YtDlp = 'yt-dlp.exe')
$ErrorActionPreference = 'Stop'
# Match the application's PATH lookup when several installations exist.
$engine = (Get-Command $YtDlp -CommandType Application | Select-Object -First 1).Source
$ffmpeg = (Get-Command ffmpeg.exe -CommandType Application | Select-Object -First 1).Source
$ffprobe = (Get-Command ffprobe.exe -CommandType Application | Select-Object -First 1).Source
$workDir = Join-Path ([IO.Path]::GetTempPath()) ('author-check-' + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $workDir
$originalEncoding = [Console]::OutputEncoding

function Invoke-LocalFixture {
    param([object]$Data, [string[]]$Options)
    $fixture = Join-Path $workDir 'fixture.json'
    $Data | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $fixture -Encoding utf8
    # File URLs and unfiltered fixtures are for this generated offline sample only.
    & $engine --ignore-config --no-plugin-dirs --no-cache-dir --encoding utf-8 --enable-file-urls --no-clean-info-json --load-info-json $fixture @Options
    if ($LASTEXITCODE -ne 0) { throw "yt-dlp failed ($LASTEXITCODE)" }
}

try {
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    & $engine --ignore-config --no-plugin-dirs --version
    if ($LASTEXITCODE -ne 0) { throw 'yt-dlp startup failed' }
    $source = Join-Path $workDir 'input.mp4'
    & $ffmpeg -v error -f lavfi -i 'testsrc2=size=320x180:rate=12:duration=1' -f lavfi -i 'sine=frequency=440:duration=1' -c:v mpeg4 -c:a aac $source
    if ($LASTEXITCODE -ne 0) { throw 'FFmpeg sample generation failed' }
    $uri = ([uri]$source).AbsoluteUri
    $title = '样例 "标题" || A, B % 100'
    $items = foreach ($n in 1..20) {
        @{ id = "demo$n"; title = "$title$n"; uploader = '测试作者'; url = $uri; ext = 'mp4'
           extractor = 'generic'; extractor_key = 'Generic'; webpage_url = $uri }
    }
    $playlist = @{ _type = 'playlist'; id = 'test'; title = 'test'; entries = $items
                   extractor = 'generic'; extractor_key = 'Generic'; webpage_url = $uri }
    $rows = Invoke-LocalFixture -Data $playlist -Options @('--flat-playlist','--playlist-items','1-5,10-15,20','-j')
    $selected = @($rows | ForEach-Object { ConvertFrom-Json -InputObject $_ })
    $expected = (1..5 + 10..15 + 20) | ForEach-Object { "demo$_" }
    if (($selected.id -join ',') -cne ($expected -join ',')) { throw 'Unexpected playlist selection' }
    if ($selected[0].title -cne $items[0].title) { throw 'Title mismatch in playlist' }
    Write-Output "PASS playlist $($selected.Count)/20"
    $events = @(Invoke-LocalFixture -Data $items[0] -Options @(
        '--no-simulate','--windows-filenames','--progress','--newline',
        '--progress-template','download:PROGRESS %(progress.status)s %(progress.downloaded_bytes)s',
        '--print','after_move:RESULT %(.{id,title,filepath})j',
        '-P',$workDir,'-o','中文 路径/[%(id)s] [%(title)s].%(ext)s'
    ))
    if (!($events -match '^PROGRESS downloading ') -or !($events -match '^PROGRESS finished ')) {
        throw 'Missing progress events'
    }
    $results = @($events -match '^RESULT ')
    if ($results.Count -ne 1) { throw 'Expected one final file' }
    $final = ConvertFrom-Json -InputObject $results[0].Substring(7)
    if ($final.id -cne $items[0].id -or $final.title -cne $items[0].title) { throw 'Final metadata mismatch' }
    if ((Split-Path -Parent $final.filepath) -ne (Join-Path $workDir '中文 路径')) { throw 'Unexpected destination' }
    if ((Get-FileHash -LiteralPath $source).Hash -ne (Get-FileHash -LiteralPath $final.filepath).Hash) {
        throw 'File hash mismatch'
    }
    $streams = & $ffprobe -v error -show_entries stream=codec_type -of json $final.filepath | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or 'audio' -notin $streams.streams.codec_type -or 'video' -notin $streams.streams.codec_type) {
        throw 'Missing audio or video'
    }
    Write-Output 'PASS progress, metadata, Windows path, SHA-256 and audio/video streams'
} finally {
    [Console]::OutputEncoding = $originalEncoding
    $resolved = (Resolve-Path -LiteralPath $workDir).Path
    if ($resolved -eq $workDir -and (Split-Path -Leaf $resolved) -match '^author-check-[a-f0-9]{32}$') {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
