<#
  Monta em target\pascal o compilador e as bibliotecas que vão junto com o PasCraft, para a IDE
  não precisar do Lazarus instalado.
  -Lazarus: um Lazarus já compilado com o Free Pascal que vai junto, com o código-fonte dos dois.
  -Compilador: a pasta `compiler` do código do Free Pascal. A licença dele pede que acompanhe.
#>
param(
    [string]$Lazarus = 'C:\Lazarus-fpc324',
    [string]$Versao = '3.2.4',
    [string]$Compilador = "C:\fpcbuild-$Versao\fpcsrc\compiler",
    [string]$Destino = (Join-Path (Split-Path $PSScriptRoot) 'target\pascal')
)
$ErrorActionPreference = 'Stop'
$alvo = 'x86_64-win64'

# Os que já começam instalados (DEFAULTS, em pascraft_package_manager.rs) e os que a IDE usa
$pacotes = 'LCL', 'FpDebug', 'IDEIntf', 'LazControls', 'SynEditDsgn', 'LazControlDsgn', 'DateTimeCtrlsDsgn',
    'RunTimeTypeInfoControls', 'laz.virtualtreeview_package', 'TAChartLazarusPkg', 'SQLDBLaz', 'DBFLaz',
    'SDFLaz', 'MemDSLaz', 'Printer4Lazarus', 'TurboPowerIPro'
# Só o código, para compilar quando um projeto usar
$pacotes += 'LazReport', 'LazOpenGLContext', 'LCLFPReport', 'WebLaz', 'LazDaemon'
# Grandes ou de outros sistemas, e raros em programas para Windows
$fora = 'googleapi', 'odata', 'gtk1', 'gtk2', 'gnome1', 'pastojs', 'fcl-sdo', 'fpmkunit', 'aspell',
    'x11', 'cairo', 'opencl', 'ptc', 'graph', 'libgd', 'svgalib', 'lua', 'gdbint', 'gdbm', 'ncurses'

# Cada arquivo aberto em segundo plano segura a cópia: poucas linhas de execução bastam
function Copy-Folder([string]$From, [string]$To, [string[]]$Skip = @(), [string[]]$SkipFiles = @()) {
    if (-not (Test-Path $From)) { throw "Pasta não encontrada: $From" }
    $options = @('/E', '/MT:8', '/NFL', '/NDL', '/NP', '/NJH', '/NJS', '/R:2', '/W:1')
    if ($Skip) { $options += @('/XD') + $Skip }
    if ($SkipFiles) { $options += @('/XF') + $SkipFiles }
    robocopy $From $To @options | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "A cópia de $From falhou." }
}

if (Test-Path $Destino) { Remove-Item $Destino -Recurse -Force }
$fpc = "fpc\$Versao"

# O compilador. Ele monta e liga sozinho, e o fpcres compila os recursos
# O fpc.exe é o do pacote oficial (fpc-VERSAO.x86_64-win64.tar): o Defender acusa o compilado aqui
$bin = "$fpc\bin\$alvo"
New-Item -ItemType Directory -Force "$Destino\$bin" | Out-Null
foreach ($file in 'fpc.exe', 'ppcx64.exe', 'fpcres.exe') { Copy-Item "$Lazarus\$bin\$file" "$Destino\$bin" }
# A IDE informa a pasta nesta variável, então ele funciona onde for instalado
$cfg = [IO.File]::ReadAllText("$Lazarus\$bin\fpc.cfg")
$fixed = [regex]::Escape("$Lazarus\fpc\") + '(\$FPCVERSION|' + [regex]::Escape($Versao) + ')'
$cfg = [regex]::Replace($cfg, $fixed, { '$PASCRAFT_FPC$' }, 'IgnoreCase')
if ($cfg -match '(?im)^[^#].*[a-z]:\\') { throw "Sobrou um caminho fixo no fpc.cfg: $($Matches[0])" }
[IO.File]::WriteAllText("$Destino\$bin\fpc.cfg", $cfg)
# No lugar do windres do GNU: repassa os .rc para o fpcres
$temp = Join-Path ([IO.Path]::GetTempPath()) 'pascraft-windres'
New-Item -ItemType Directory -Force $temp | Out-Null
& "$Lazarus\$bin\ppcx64.exe" '-O2' '-Xs' '-XX' '-v0' "-FU$temp" "-FE$Destino\$bin" "$PSScriptRoot\windres.lpr"
if ($LASTEXITCODE) { throw 'O windres não compilou.' }
Copy-Folder "$Lazarus\$fpc\msg" "$Destino\$fpc\msg"

$units = Get-ChildItem "$Lazarus\$fpc\units\$alvo" -Directory | Where-Object Name -NotIn $fora
foreach ($folder in $units) { Copy-Folder $folder.FullName "$Destino\$fpc\units\$alvo\$($folder.Name)" }
# O código: o assistente completa por ele, e a licença pede
Copy-Folder "$Lazarus\$fpc\source\rtl" "$Destino\$fpc\source\rtl" @('units')
foreach ($folder in $units) {
    $source = "$Lazarus\$fpc\source\packages\$($folder.Name)"
    if (Test-Path $source) {
        Copy-Folder $source "$Destino\$fpc\source\packages\$($folder.Name)" @('units', 'examples', 'tests')
    }
}
Copy-Folder $Compilador "$Destino\$fpc\source\compiler" @('units')
Get-ChildItem "$Compilador\COPYING*" | Copy-Item -Destination "$Destino\$fpc"

# Os pacotes e tudo o que eles pedem
$links = @{}
foreach ($link in Get-ChildItem "$Lazarus\packager\globallinks\*.lpl") {
    $name = $link.BaseName.Substring(0, $link.BaseName.LastIndexOf('-')).ToLower()
    $links[$name] = @{ Link = $link; File = (Get-Content $link -Raw).Trim().Replace('$(LazarusDir)', $Lazarus).Replace('/', '\') }
}
$queue = [Collections.Generic.Queue[string]]::new()
$pacotes | ForEach-Object { $queue.Enqueue($_) }
$folders = @{}
$seen = @{}
New-Item -ItemType Directory -Force "$Destino\packager\globallinks" | Out-Null
while ($queue.Count) {
    $name = $queue.Dequeue().ToLower()
    if ($seen[$name]) { continue }
    $seen[$name] = $true
    $package = $links[$name]
    if (-not $package) {
        if ($name -in $pacotes) { throw "Pacote não encontrado: $name" }
        continue # vem com o Free Pascal
    }
    Copy-Item $package.Link "$Destino\packager\globallinks"
    $folders[(Split-Path $package.File)] = $true
    foreach ($node in ([xml](Get-Content $package.File -Raw)).SelectNodes('//RequiredPkgs//PackageName')) {
        $queue.Enqueue($node.Value)
    }
}
foreach ($folder in $folders.Keys | Where-Object { $_ -notlike "$Lazarus\lcl*" -and $_ -notlike "$Lazarus\packager*" }) {
    $target = $folder.Replace($Lazarus, $Destino)
    Copy-Folder $folder $target @('examples', 'example', 'demo', 'demos', 'Demos', 'test', 'tests', 'docs', 'backup')
}

# A LCL, só para Windows
Copy-Folder "$Lazarus\lcl" "$Destino\lcl" @("$Lazarus\lcl\interfaces", "$Lazarus\lcl\tests")
New-Item -ItemType Directory -Force "$Destino\lcl\interfaces" | Out-Null
Get-ChildItem "$Lazarus\lcl\interfaces" -File | Copy-Item -Destination "$Destino\lcl\interfaces"
Copy-Folder "$Lazarus\lcl\interfaces\win32" "$Destino\lcl\interfaces\win32"
Copy-Folder "$Lazarus\packager\registration" "$Destino\packager\registration"
Copy-Folder "$Lazarus\packager\units" "$Destino\packager\units"
Copy-Item "$Lazarus\COPYING*" $Destino

$size = (Get-ChildItem $Destino -Recurse -File | Measure-Object Length -Sum)
"{0}: {1:N0} MB em {2:N0} arquivos, {3} pacotes" -f $Destino, ($size.Sum / 1MB), $size.Count, (Get-ChildItem "$Destino\packager\globallinks").Count
