param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("validate", "preview", "preview-all", "run", "package")]
    [string]$Action,

    [string]$Spec = "",
    [string]$PresetsDir = "presets",
    [string]$Out = "",
    [string]$OutDir = "preview_all",
    [string]$Style = "",
    [switch]$Release,
    [switch]$Embed
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot

try {
    function Ensure-Binary {
        if ($Release) {
            Write-Host "Building release binary..."
            cargo build --release
            if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
            return (Join-Path $repoRoot "target\release\pet-cursor.exe")
        } else {
            Write-Host "Building debug binary..."
            cargo build
            if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
            return (Join-Path $repoRoot "target\debug\pet-cursor.exe")
        }
    }

    switch ($Action) {
        "validate" {
            if (-not $Spec) { throw "-Spec <path.json> is required for validate" }
            $bin = Ensure-Binary
            & $bin --validate-spec $Spec
            exit $LASTEXITCODE
        }
        "preview" {
            if (-not $Spec) { throw "-Spec <path.json> is required for preview" }
            $bin = Ensure-Binary
            if ($Out) {
                & $bin --preview-spec $Spec $Out
            } else {
                & $bin --preview-spec $Spec
            }
            exit $LASTEXITCODE
        }
        "preview-all" {
            $bin = Ensure-Binary
            & $bin --preview-all $PresetsDir $OutDir
            exit $LASTEXITCODE
        }
        "run" {
            if (-not $Spec) { throw "-Spec <path.json> is required for run" }
            $bin = Ensure-Binary
            $argsList = @("--spec", $Spec)
            if ($Style) { $argsList += @("--style", $Style) }
            & $bin @argsList
            exit $LASTEXITCODE
        }
        "package" {
            if (-not $Spec) { throw "-Spec <path.json> is required for package" }
            $json = Get-Content -Path $Spec -Raw -Encoding UTF8 | ConvertFrom-Json
            $petId = $json.id
            if (-not $petId) { throw "Spec JSON missing 'id' field" }
            $pkgDir = if ($OutDir -and $OutDir -ne "preview_all") { $OutDir } else { Join-Path $repoRoot "dist\custom_$petId" }
            if (Test-Path $pkgDir) { Remove-Item -Recurse -Force $pkgDir }
            New-Item -ItemType Directory -Force -Path $pkgDir | Out-Null

            if ($Embed) {
                $env:PET_CURSOR_EMBED_SPEC = Get-Content -Path $Spec -Raw -Encoding UTF8
                Write-Host "Embedding spec into release binary (target\release)..."
                cargo build --release
                $rc = $LASTEXITCODE
                Remove-Item Env:PET_CURSOR_EMBED_SPEC -ErrorAction SilentlyContinue
                if ($rc -ne 0) { exit $rc }
            } else {
                if (-not (Test-Path (Join-Path $repoRoot "target\release\pet-cursor.exe"))) {
                    cargo build --release
                    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
                }
                Copy-Item -Path $Spec -Destination (Join-Path $pkgDir "pet_spec.json") -Force
            }

            Copy-Item -Path (Join-Path $repoRoot "target\release\pet-cursor.exe") -Destination (Join-Path $pkgDir "pet-cursor.exe") -Force
            foreach ($f in @("LICENSE", "THIRD_PARTY_NOTICES.md")) {
                $fp = Join-Path $repoRoot $f
                if (Test-Path $fp) { Copy-Item -Path $fp -Destination $pkgDir -Force }
            }
            $zipPath = Join-Path (Split-Path -Parent $pkgDir) "PetCursor-$petId-win64.zip"
            if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
            Compress-Archive -Path (Join-Path $pkgDir "*") -DestinationPath $zipPath
            $hash = (Get-FileHash -Path $zipPath -Algorithm SHA256).Hash.ToLower()
            Write-Host "Packaged: $zipPath"
            Write-Host "SHA256:   $hash"
        }
    }
} finally {
    Pop-Location
}
