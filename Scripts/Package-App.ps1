# Builds a release of the Rust app (icon-picker). In the output folder it leaves:
#   IconPicker-<version>-setup.exe      the installer
#   IconPicker-<version>-portable.zip   an "Icon Picker" folder: IconPicker.exe, the licenses and the file that marks a portable copy
#   a .sha256 of each
# It publishes nothing. The release workflow uploads the files; icon-picker\smoke\packages.py builds test versions with it.
# Needs PowerShell 7, Node.js and Rust.
param(
    # Where the files go. Those of an earlier run are replaced.
    [Parameter(Mandatory)] [string] $OutputFolder,
    # Merged over the release's settings: a test build's own name and version.
    [string] $TestConfig
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$app = Join-Path $root 'icon-picker'
$settingsFiles = @('src-tauri/tauri.release.conf.json')
if ($TestConfig) { $settingsFiles += (Resolve-Path $TestConfig).Path }

function Assert-Success([string] $What) {
    if ($LASTEXITCODE -ne 0) { throw "$What failed ($LASTEXITCODE)." }
}

Push-Location $app
try {
    $version = (Get-Content package.json -Raw | ConvertFrom-Json).version
    $cargoVersion = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
    if ($cargoVersion -ne $version) { throw "Cargo.toml has version $cargoVersion but package.json has ${version}: bump both together." }
    $name = 'Icon Picker'
    foreach ($file in $settingsFiles) {
        $settings = Get-Content $file -Raw | ConvertFrom-Json
        if ($settings.productName) { $name = $settings.productName }
        if ($settings.version) { $version = $settings.version }
    }
    $settingsArguments = $settingsFiles | ForEach-Object { '--config', $_ }
    npx --no-install tauri build @settingsArguments
    Assert-Success 'The build'
    $target = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).target_directory
    Assert-Success 'Finding the build'

    New-Item -ItemType Directory -Force $OutputFolder | Out-Null
    $OutputFolder = (Resolve-Path $OutputFolder).Path
    $setup = Join-Path $OutputFolder "IconPicker-$version-setup.exe"
    $zip = Join-Path $OutputFolder "IconPicker-$version-portable.zip"
    foreach ($file in $setup, $zip) { Remove-Item -LiteralPath $file, "$file.sha256" -ErrorAction SilentlyContinue }
    Copy-Item -LiteralPath "$target/release/bundle/nsis/${name}_${version}_x64-setup.exe" $setup
    $nsisSig = "$target/release/bundle/nsis/${name}_${version}_x64-setup.exe.sig"
    if ($env:TAURI_SIGNING_PRIVATE_KEY -and (Test-Path -LiteralPath $nsisSig)) {
        Copy-Item -LiteralPath $nsisSig "$setup.sig"
    }

    # In a folder of the same name as in every earlier zip, so extracting it to the same place updates that copy and keeps its data folder.
    $staging = Join-Path ([IO.Path]::GetTempPath()) "icon-picker-$([guid]::NewGuid())"
    try {
        $folder = New-Item -ItemType Directory "$staging/Icon Picker"
        Copy-Item -LiteralPath "$target/release/IconPicker.exe" $folder
        Copy-Item -LiteralPath "$root/LICENSE" "$folder/LICENSE.txt"
        Copy-Item -LiteralPath "$root/THIRD-PARTY-NOTICES.md" $folder
        $meta = [ordered]@{
            schemaVersion = 1
            installKind   = 'portable'
            dataLocation  = 'local'
            _note         = 'Managed by Fuzen-Kit. Controls install metadata and data storage location.'
        }
        [System.IO.File]::WriteAllText(
            (Join-Path $folder.FullName '.meta.json'),
            ($meta | ConvertTo-Json -Depth 3),
            [System.Text.UTF8Encoding]::new($false)
        )
        [IO.Compression.ZipFile]::CreateFromDirectory("$staging/Icon Picker", $zip, 'Optimal', $true)
    } finally {
        Remove-Item -LiteralPath $staging -Recurse -Force -ErrorAction SilentlyContinue
    }

    if ($env:TAURI_SIGNING_PRIVATE_KEY) {
        npx --no-install tauri signer sign --app-version $version $zip
        Assert-Success 'Signing the portable zip'
    }

    foreach ($file in $setup, $zip) {
        $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        Set-Content -LiteralPath "$file.sha256" "$hash  $(Split-Path -Leaf $file)" -Encoding ascii
    }
    Write-Host "Made $name $version in $OutputFolder"
} finally {
    Pop-Location
}
