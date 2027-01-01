<#
  Gera o instalador e o .zip em target\versao.
  Precisa do Inno Setup 6 ou 7. -Iscc: o caminho do ISCC.exe, se não estiver na pasta usual.
  -Lazarus: de onde montar-pascal.ps1 tira o compilador e as bibliotecas que vão junto.
#>
param(
    [string]$Iscc = (Get-Item "$env:ProgramFiles\Inno Setup 7\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" `
        -ErrorAction Ignore | Select-Object -First 1),
    [string]$Lazarus = 'C:\Lazarus-fpc324'
)

$ErrorActionPreference = 'Stop'
if (-not $Iscc) { throw 'Inno Setup não encontrado. Informe -Iscc.' }
$root = Split-Path $PSScriptRoot
Push-Location $root
try {
    # O compilador grava os caminhos desta máquina no executável, com o nome do usuário
    $cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME\.cargo" }
    $rustup = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { "$HOME\.rustup" }
    $flags = @("$cargo=cargo", "$rustup=rustup", "$root=pascraft") |
        ForEach-Object { "'--remap-path-prefix=$_'" }
    cargo build --release --locked --target-dir target\temp\publicar `
        --config "target.x86_64-pc-windows-msvc.rustflags=[$($flags -join ',')]"
    if ($LASTEXITCODE) { throw 'A compilação falhou.' }
    $exe = Join-Path $root 'target\temp\publicar\release\pascraft.exe'
    $content = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($exe))
    if ($content.Contains($HOME, 'OrdinalIgnoreCase')) { throw 'O executável tem caminhos desta máquina.' }
    $meta = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
    $app = $meta.packages | Where-Object name -eq 'pascraft'
    $version = $app.version

    $out = Join-Path $root 'target\versao'
    if (Test-Path $out) { Remove-Item $out -Recurse -Force }
    $files = Join-Path $out "PasCraft-$version"
    New-Item -ItemType Directory $files | Out-Null
    Copy-Item $exe, 'LICENSE', 'README.md', 'README.en.md' $files
    New-Item -ItemType Directory "$files\source\componentes", "$files\plugins\organizar" | Out-Null
    # Só o que está no repositório, sem o que o Lazarus tenha compilado ali
    foreach ($file in git ls-files --cached --others --exclude-standard componentes plugins) {
        if ($file -match '^componentes/[^/]+/(testes/|.*\.sh$|\.gitignore$)') { continue }
        # No repositório, os pacotes da IDE ficam em componentes
        $target = Join-Path $files ($file -replace '^componentes/', 'source/componentes/')
        New-Item -ItemType Directory -Force (Split-Path $target) | Out-Null
        Copy-Item $file $target
    }

    # A DLL do Skia, que o LMX usa, não está no Git
    if (-not (Test-Path 'componentes\LMX\libSkiaSharp.dll')) { throw 'Falta a DLL do Skia. Rode: sh componentes/LMX/baixar-skia.sh' }
    Copy-Item 'componentes\LMX\libSkiaSharp.dll' "$files\source\componentes\LMX"

    if (-not (Test-Path 'target\fpc32')) { & "$PSScriptRoot\montar-fpc32.ps1" -Fpc "$Lazarus\fpc\3.2.4\bin\x86_64-win64" }
    # O compilador, a LCL e os pacotes, para não precisar do Lazarus. As licenças vão lá dentro
    & "$PSScriptRoot\montar-pascal.ps1" -Lazarus $Lazarus -Pasta $files

    # As licenças das bibliotecas pedem que o texto delas acompanhe o programa
    $used = cargo tree --locked -e normal --target x86_64-pc-windows-msvc --prefix none --format '{p}' |
        ForEach-Object { ($_ -split ' ')[0, 1] -join ' ' } | Sort-Object -Unique
    $text = [Text.StringBuilder]::new()
    [void]$text.AppendLine("Bibliotecas usadas pelo PasCraft $version, com as licenças de cada uma.`n")
    [void]$text.AppendLine("=== JetBrains Mono (SIL OFL 1.1) ===`n")
    [void]$text.AppendLine((Get-Content 'assets\JetBrainsMono-OFL.txt' -Raw))
    [void]$text.AppendLine("=== IBM Plex Sans (SIL OFL 1.1) ===`n")
    [void]$text.AppendLine((Get-Content 'assets\IBMPlexSans-OFL.txt' -Raw))
    $missing = @()
    $apache = $null
    foreach ($package in $meta.packages | Sort-Object name) {
        if ($package.name -eq 'pascraft' -or "$($package.name) v$($package.version)" -notin $used) { continue }
        [void]$text.AppendLine("=== $($package.name) $($package.version) ($($package.license)) ===")
        [void]$text.AppendLine("$($package.repository)`n")
        $texts = Get-ChildItem (Split-Path $package.manifest_path) -File -Recurse |
            Where-Object {
                $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE)' -or
                ($_.Directory.Name -eq 'fonts' -and $_.Extension -eq '.txt')
            } |
            Where-Object Extension -NotIn '.rs', '.ttf'
        if (-not $apache) { $apache = $texts | Where-Object Name -Match 'APACHE' | Select-Object -First 1 }
        # Algumas só dizem o nome da licença, que tem um texto único
        if (-not $texts -and $package.license -eq 'BSL-1.0') { $texts = Get-Item 'versao\licenca-BSL-1.0.txt' }
        if (-not $texts) { $missing += "$($package.name) ($($package.license))" }
        foreach ($license in $texts) { [void]$text.AppendLine((Get-Content $license.FullName -Raw)) }
    }
    if ($missing) {
        [void]$text.AppendLine("=== Pacotes que não trazem o texto da licença ===`n")
        [void]$text.AppendLine(($missing -join "`n"))
        [void]$text.AppendLine("`nTodos aceitam a licença Apache 2.0, usada aqui:`n")
        [void]$text.AppendLine((Get-Content $apache.FullName -Raw))
        $other = $missing | Where-Object { $_ -notmatch 'Apache-2.0' }
        if ($other) { throw "Falta o texto da licença de: $($other -join ', ')" }
    }
    New-Item -ItemType Directory "$files\licencas" | Out-Null
    Set-Content "$files\licencas\LICENCAS-DE-TERCEIROS.txt" $text.ToString() -Encoding utf8

    Compress-Archive $files "$out\PasCraft-$version.zip"
    & $Iscc /Qp "/DVersao=$version" "/DPasta=$files" "/DSaida=$out" "$PSScriptRoot\PasCraft.iss"
    if ($LASTEXITCODE) { throw 'O Inno Setup falhou.' }
    Get-ChildItem $out -File | Where-Object Extension -In '.exe', '.zip' | ForEach-Object {
        "{0}  {1}" -f (Get-FileHash $_.FullName).Hash.ToLower(), $_.Name
    } | Tee-Object "$out\SHA256.txt"
}
finally { Pop-Location }
