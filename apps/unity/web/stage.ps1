# Copies the Unity web build (apps/unity/Builds/web) into apps/unity/web/dist, which is committed
# with Git LFS. Pushing it to main makes GitHub Actions build and push
# ghcr.io/bkrajendra/srishti-unity-web (.github/workflows/unity-web-image.yml).
# Usage (from the repository root):  pwsh apps/unity/web/stage.ps1
$ErrorActionPreference = 'Stop'
$root = git rev-parse --show-toplevel
$build = Join-Path $root 'apps/unity/Builds/web'
$dist = Join-Path $root 'apps/unity/web/dist'
if (-not (Test-Path (Join-Path $build 'index.html'))) { throw "No web build in $build. In Unity: Srishti > Build for the web." }
$secrets = Get-ChildItem $build -Recurse -Force -File | Where-Object { $_.Extension -in '.pem', '.key', '.pfx', '.p12', '.crt' -or $_.Name -like '.env*' }
if ($secrets) { throw "Refusing to stage: secret-looking files in the build: $($secrets.FullName -join ', ')" }
if (Test-Path $dist) { Remove-Item $dist -Recurse -Force }
Copy-Item $build $dist -Recurse
git -C $root add -A -- apps/unity/web/dist
Write-Host "Staged $((Get-ChildItem $dist -Recurse -File | Measure-Object Length -Sum).Sum / 1MB) MB. Commit and push to main to build the image."
