# Builds the Microsoft Store package: dist\SidebarDock.msix.
# The three identity values come from Partner Center > your app > Product management > Product identity.
# The Store signs the package itself, so no certificate is needed here.
param(
    [Parameter(Mandatory)] [string] $IdentityName,   # Package/Identity/Name, e.g. 12345SaqibZafar.SidebarDock
    [Parameter(Mandatory)] [string] $Publisher,      # Package/Identity/Publisher, e.g. CN=1A2B3C4D-...
    [Parameter(Mandatory)] [string] $PublisherName,  # Package/Properties/PublisherDisplayName
    [switch] $NoBuild
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent

# Store versions have four parts and the last must be 0.
$v = (Select-String -Path "$root\Cargo.toml" -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
$version = "$v.0"

if (-not $NoBuild) {
    Push-Location $root
    # Cargo writes progress to stderr, which Windows PowerShell would treat as an error.
    $ErrorActionPreference = 'Continue'
    cargo build --release 2>&1 | ForEach-Object { "$_" }
    $ErrorActionPreference = 'Stop'
    if ($LASTEXITCODE) { throw "cargo build failed" }
    Pop-Location
}

$stage = "$root\target\msix"
Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory "$stage\Assets" | Out-Null
Copy-Item "$root\target\release\SidebarDock.exe" $stage
Copy-Item "$PSScriptRoot\Assets\*" "$stage\Assets"
# Licences travel with the program: MIT for the code, SIL Open Font License for the embedded Geist typeface.
Copy-Item "$root\LICENSE" "$stage\LICENSE.txt"
Copy-Item "$root\assets\Geist-OFL.txt" "$stage\Geist-OFL.txt"
Copy-Item "$root\assets\GeoNames-NOTICE.txt" "$stage\GeoNames-NOTICE.txt"
$m = Get-Content "$PSScriptRoot\AppxManifest.xml" -Raw
$m = $m.Replace('{IDENTITY_NAME}', $IdentityName).Replace('{PUBLISHER}', [Security.SecurityElement]::Escape($Publisher)).Replace('{PUBLISHER_NAME}', [Security.SecurityElement]::Escape($PublisherName)).Replace('{VERSION}', $version)
[IO.File]::WriteAllText("$stage\AppxManifest.xml", $m)

$kits = "${env:ProgramFiles(x86)}\Windows Kits\10\bin"
$makeappx = Get-ChildItem $kits -Recurse -Filter makeappx.exe | Where-Object { $_.DirectoryName -like '*\x64' } | Sort-Object FullName -Descending | Select-Object -First 1
if (-not $makeappx) { throw "MakeAppx.exe not found. Install the Windows SDK." }

New-Item -ItemType Directory "$root\dist" -Force | Out-Null
$out = "$root\dist\SidebarDock.msix"
& $makeappx.FullName pack /d $stage /p $out /o | Select-Object -Last 3
if ($LASTEXITCODE) { throw "makeappx failed" }
Write-Host "Built $out (version $version)"
