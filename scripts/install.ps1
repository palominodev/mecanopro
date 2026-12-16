# MecanoPro: instalador de binarios precompilados para Windows.
#
#   irm https://raw.githubusercontent.com/palominodev/mecanopro/master/scripts/install.ps1 | iex
#
# Variables de entorno opcionales:
#   MECANOPRO_VERSION       Version a instalar (por ejemplo v0.1.0). Por defecto: la ultima publicada.
#   MECANOPRO_INSTALL_DIR   Carpeta de instalacion. Por defecto: %LOCALAPPDATA%\mecanopro\bin

& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $Repo = 'palominodev/mecanopro'
    $Target = 'x86_64-pc-windows-msvc'

    Write-Host ''
    Write-Host '  MECANOPRO :: INSTALADOR'
    Write-Host ''

    $Version = $env:MECANOPRO_VERSION
    if (-not $Version) {
        Write-Host '  > Consultando la ultima version publicada...'
        $Latest = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ 'User-Agent' = 'mecanopro-installer' }
        $Version = $Latest.tag_name
        if (-not $Version) {
            throw 'No se pudo determinar la ultima version. Define $env:MECANOPRO_VERSION.'
        }
    }

    $InstallDir = $env:MECANOPRO_INSTALL_DIR
    if (-not $InstallDir) {
        $InstallDir = Join-Path $env:LOCALAPPDATA 'mecanopro\bin'
    }

    $Archive = "mecanopro-$Version-$Target.zip"
    $BaseUrl = "https://github.com/$Repo/releases/download/$Version"
    $TmpDir = Join-Path ([IO.Path]::GetTempPath()) ("mecanopro-" + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $TmpDir | Out-Null

    try {
        $ArchivePath = Join-Path $TmpDir $Archive
        $SumsPath = Join-Path $TmpDir 'SHA256SUMS.txt'

        Write-Host "  > Descargando $Archive..."
        Invoke-WebRequest -Uri "$BaseUrl/$Archive" -OutFile $ArchivePath -UseBasicParsing
        Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS.txt" -OutFile $SumsPath -UseBasicParsing

        Write-Host '  > Verificando checksum SHA-256...'
        $Expected = $null
        foreach ($Line in Get-Content -Path $SumsPath) {
            $Parts = $Line.Trim() -split '\s+', 2
            if ($Parts.Count -eq 2 -and $Parts[1].TrimStart('*') -ceq $Archive) {
                $Expected = $Parts[0]
                break
            }
        }
        if (-not $Expected) {
            throw "Error de verificacion: SHA256SUMS.txt no tiene un checksum para $Archive. No se instalo nada."
        }
        $Actual = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash
        if ($Actual -ne $Expected) {
            throw "Error de verificacion: el checksum de $Archive no coincide (esperado $Expected, obtenido $Actual). No se instalo nada."
        }
        Write-Host '  [OK] Checksum verificado'

        $ExtractDir = Join-Path $TmpDir 'extract'
        Expand-Archive -Path $ArchivePath -DestinationPath $ExtractDir
        $Exe = Join-Path $ExtractDir 'mecanopro.exe'
        if (-not (Test-Path -Path $Exe -PathType Leaf)) {
            throw "El archivo $Archive no contiene mecanopro.exe."
        }

        New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
        Copy-Item -Path $Exe -Destination (Join-Path $InstallDir 'mecanopro.exe') -Force
        Write-Host "  [OK] Despegue completo. MecanoPro $Version quedo en $InstallDir\mecanopro.exe"

        $UserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
        $Segments = @()
        if ($UserPath) { $Segments = $UserPath -split ';' | Where-Object { $_ } }
        $Wanted = $InstallDir.TrimEnd('\')
        $Present = $Segments | Where-Object { $_.TrimEnd('\') -ieq $Wanted }
        if ($Present) {
            Write-Host '  > Lanzala con: mecanopro'
        } else {
            $NewPath = (@($Segments) + $InstallDir) -join ';'
            [Environment]::SetEnvironmentVariable('Path', $NewPath, 'User')
            Write-Host "  [!] Se agrego $InstallDir a tu PATH de usuario."
            Write-Host '  [!] Reinicia la terminal y lanzala con: mecanopro'
        }
    } finally {
        Remove-Item -Path $TmpDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
