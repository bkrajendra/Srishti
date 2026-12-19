# Builds and pushes ghcr.io/bkrajendra/srishti-unity-web from apps/unity/Builds/web.
# Needs Docker Desktop running and a ghcr login:  gh auth token | docker login ghcr.io -u bkrajendra --password-stdin
# Usage (from the repository root):  pwsh apps/unity/web/publish.ps1 [-NoPush]
param([switch]$NoPush)
$ErrorActionPreference = 'Stop'

$root = git rev-parse --show-toplevel
$unity = Join-Path $root 'apps/unity'
$build = Join-Path $unity 'Builds/web'
if (-not (Test-Path (Join-Path $build 'index.html'))) { throw "No web build in $build. Build the Web profile first." }
$secrets = Get-ChildItem $build -Recurse -Include *.pem, *.key, *.pfx, *.p12, .env -File
if ($secrets) { throw "Refusing to publish: secret-looking files in the build: $($secrets.FullName -join ', ')" }

$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"(.+)"' | Select-Object -First 1).Matches.Groups[1].Value
if (-not $version) { throw 'No workspace version in Cargo.toml' }
$sha = git rev-parse --short=12 HEAD
$image = 'ghcr.io/bkrajendra/srishti-unity-web'

docker build -f (Join-Path $unity 'web/Dockerfile') -t "${image}:${version}" -t "${image}:sha-${sha}" -t "${image}:latest" $unity
if ($LASTEXITCODE) { throw 'docker build failed' }
if ($NoPush) { Write-Host "Built ${image}:${version} (not pushed)"; exit 0 }
foreach ($tag in $version, "sha-$sha", 'latest') {
    docker push "${image}:${tag}"
    if ($LASTEXITCODE) { throw "docker push ${image}:${tag} failed" }
}
Write-Host "Pushed ${image}:${version}. Then: kubectl -n srishti rollout restart deployment/srishti-unity-web"
