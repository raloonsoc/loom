param([switch]$Uninstall)

function Install-Loom {
    param([switch]$Uninstall)

    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'

    $releaseUrl = 'https://github.com/raloonsoc/loom/releases/latest/download'
    $asset = 'Loom-windows-x86_64.zip'
    $installDir = Join-Path $env:LOCALAPPDATA 'Programs\Loom'
    $executable = Join-Path $installDir 'loom.exe'
    $shortcuts = @(
        (Join-Path ([Environment]::GetFolderPath('Programs')) 'Loom.lnk'),
        (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Loom.lnk')
    )

    if (Get-Process -Name 'loom' -ErrorAction SilentlyContinue) {
        throw 'Loom is running. Close it and run the installer again.'
    }

    if ($Uninstall) {
        Remove-Item -LiteralPath $installDir -Recurse -Force -ErrorAction SilentlyContinue
        foreach ($shortcut in $shortcuts) {
            Remove-Item -LiteralPath $shortcut -Force -ErrorAction SilentlyContinue
        }
        Write-Host 'Uninstalled Loom. Your settings and cache were kept.'
        return
    }

    if (-not [Environment]::Is64BitOperatingSystem) {
        throw 'Loom only ships 64-bit Windows builds.'
    }

    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $workDir = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
    New-Item -ItemType Directory -Path $workDir | Out-Null
    try {
        $archive = Join-Path $workDir $asset
        Write-Host "Downloading $asset"
        Invoke-WebRequest -Uri "$releaseUrl/$asset" -OutFile $archive -UseBasicParsing
        Expand-Archive -LiteralPath $archive -DestinationPath (Join-Path $workDir 'loom')

        Remove-Item -LiteralPath $installDir -Recurse -Force -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Path $installDir | Out-Null
        Copy-Item -Path (Join-Path $workDir 'loom\*') -Destination $installDir -Recurse

        $shell = New-Object -ComObject WScript.Shell
        foreach ($shortcut in $shortcuts) {
            $link = $shell.CreateShortcut($shortcut)
            $link.TargetPath = $executable
            $link.WorkingDirectory = $installDir
            $link.Save()
        }

        Write-Host "Installed Loom in $installDir"
    }
    finally {
        Remove-Item -LiteralPath $workDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Install-Loom -Uninstall:$Uninstall
