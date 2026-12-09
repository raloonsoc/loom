param([switch]$Uninstall)

function Install-Loom {
    param([switch]$Uninstall)

    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'

    $releaseUrl = 'https://github.com/raloonsoc/loom/releases/latest/download'
    $asset = 'Loom-windows-x86_64-setup.exe'
    $uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{082FE823-CEBE-4C60-995A-18461CFE6069}_is1'
    $silentArguments = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
    $scriptInstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Loom'
    $scriptShortcuts = @(
        (Join-Path ([Environment]::GetFolderPath('Programs')) 'Loom.lnk'),
        (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Loom.lnk')
    )

    if (Get-Process -Name 'loom' -ErrorAction SilentlyContinue) {
        throw 'Loom is running. Close it and run the installer again.'
    }

    if ($Uninstall) {
        $registration = Get-ItemProperty -LiteralPath $uninstallKey -ErrorAction SilentlyContinue
        if ($registration) {
            $uninstaller = $registration.UninstallString.Trim('"')
            $process = Start-Process -FilePath $uninstaller -ArgumentList $silentArguments -Wait -PassThru
            if ($process.ExitCode -ne 0) {
                throw "The Loom uninstaller failed with exit code $($process.ExitCode)."
            }
        }
        Remove-Item -LiteralPath $scriptInstallDir -Recurse -Force -ErrorAction SilentlyContinue
        foreach ($shortcut in $scriptShortcuts) {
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
        $setup = Join-Path $workDir $asset
        Write-Host "Downloading $asset"
        Invoke-WebRequest -Uri "$releaseUrl/$asset" -OutFile $setup -UseBasicParsing

        $process = Start-Process -FilePath $setup -ArgumentList ($silentArguments + '/CURRENTUSER') -Wait -PassThru
        if ($process.ExitCode -ne 0) {
            throw "The Loom installer failed with exit code $($process.ExitCode)."
        }

        Write-Host 'Installed Loom. Find it in the Start menu, and remove it from Settings > Apps.'
    }
    finally {
        Remove-Item -LiteralPath $workDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Install-Loom -Uninstall:$Uninstall
