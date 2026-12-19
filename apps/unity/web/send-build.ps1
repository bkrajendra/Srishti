# Hands apps/unity/Builds/web to GitHub Actions (.github/workflows/unity-web-image.yml): packs it, uploads
# it to the draft release "unity-web-builds" and writes its checksum and name to build.txt.
# Needs gh, logged in. Usage, from the repository root:  powershell -File apps/unity/web/send-build.ps1
# Then commit and push apps/unity/web/build.txt: that starts the image build.
$ErrorActionPreference = 'Stop'
$repo = 'bkrajendra/srishti'
$release = 'unity-web-builds'
$build = Join-Path $PSScriptRoot '../Builds/web'
if (-not (Test-Path (Join-Path $build 'index.html'))) { throw "No web build in $build. In Unity: Srishti > Build for the web." }
$secrets = Get-ChildItem $build -Recurse -Include *.pem, *.key, *.pfx, *.p12, .env -File
if ($secrets) { throw "Refusing to send: secret-looking files in the build: $($secrets.FullName -join ', ')" }

$name = 'web-{0:yyyyMMdd-HHmmss}.tar.gz' -f (Get-Date).ToUniversalTime()
$file = Join-Path ([IO.Path]::GetTempPath()) $name
& "$env:SystemRoot\System32\tar.exe" -czf $file -C $build .
if ($LASTEXITCODE) { throw 'Packing failed' }
try {
    $known = gh release list -R $repo --limit 100 --json tagName --jq '.[].tagName'
    if ($known -notcontains $release) {
        gh release create $release -R $repo --draft --title 'Unity web builds (for the image workflow)' --notes 'Draft on purpose: only hands builds to GitHub Actions. Do not publish.'
        if ($LASTEXITCODE) { throw 'Creating the draft release failed' }
    }
    gh release upload $release $file -R $repo
    if ($LASTEXITCODE) { throw 'Upload failed' }
    $sum = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
    [IO.File]::WriteAllText((Join-Path $PSScriptRoot 'build.txt'), "$sum $name`n")
    Write-Host "Sent $name. Now commit and push apps/unity/web/build.txt."
}
finally { Remove-Item $file -ErrorAction SilentlyContinue }
