<#
  Monta o compilador e as bibliotecas que vão junto com o PasCraft, para a IDE não precisar do
  Lazarus instalado: compilador, source\lcl e source\componentes.
  -Pasta: a da IDE, onde fica o pascraft.exe.
  -Lazarus: um Lazarus já compilado com o Free Pascal que vai junto, com o código-fonte dos dois.
  -Fpc32: o Free Pascal de 32 bits, feito pelo montar-fpc32.ps1.
  -Compilador: a pasta `compiler` do código do Free Pascal. A licença dele pede que acompanhe.
#>
param(
    [string]$Lazarus = 'C:\Lazarus-fpc324',
    [string]$Versao = '3.2.4',
    [string]$Compilador = "C:\fpcbuild-$Versao\fpcsrc\compiler",
    [string]$Fpc32 = (Join-Path (Split-Path $PSScriptRoot) 'target\fpc32'),
    [string]$Pasta = (Join-Path (Split-Path $PSScriptRoot) 'target\release')
)
$ErrorActionPreference = 'Stop'
$alvo = 'x86_64-win64'
# Montado com a divisão do Lazarus, que o lazbuild precisa. No fim, cada parte vai para o lugar dela
$Destino = Join-Path $Pasta 'montagem'
$alvo32 = 'i386-win32'
if (-not (Test-Path "$Fpc32\bin\$alvo32\ppc386.exe")) { throw "Falta o Free Pascal de 32 bits em $Fpc32. Rode antes o montar-fpc32.ps1." }

# Os que já começam instalados (DEFAULTS, em pascraft_package_manager.rs) e os que a IDE usa
$pacotes = 'LCL', 'FpDebug', 'IDEIntf', 'LazControls', 'SynEditDsgn', 'LazControlDsgn', 'DateTimeCtrlsDsgn',
    'RunTimeTypeInfoControls', 'laz.virtualtreeview_package', 'TAChartLazarusPkg', 'SQLDBLaz', 'DBFLaz',
    'SDFLaz', 'MemDSLaz', 'Printer4Lazarus', 'TurboPowerIPro'
$prontos = $pacotes # estes também vão compilados para 32 bits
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
# O de 32 bits. O fpc.exe o procura com este nome
Copy-Item "$Fpc32\bin\$alvo32\ppc386.exe" "$Destino\$bin\ppcross386.exe"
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
foreach ($folder in Get-ChildItem "$Fpc32\units\$alvo32" -Directory | Where-Object Name -NotIn $fora) {
    Copy-Folder $folder.FullName "$Destino\$fpc\units\$alvo32\$($folder.Name)"
}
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
Copy-Item "$Lazarus\COPYING*" "$Destino\lcl"
# O código de alguns pacotes usa os ícones daqui
New-Item -ItemType Directory -Force "$Destino\images" | Out-Null
Copy-Item "$Lazarus\images\*.res" "$Destino\images"

# A LCL e os pacotes para 32 bits, compilados aqui mesmo com o que vai junto
$conf = Join-Path ([IO.Path]::GetTempPath()) 'pascraft-lazbuild'
if (Test-Path $conf) { Remove-Item $conf -Recurse -Force }
New-Item -ItemType Directory -Force $conf | Out-Null
# O lazbuild confere se acha os pacotes básicos do Lazarus, mesmo os que não vão junto
$itens = foreach ($name in $links.Keys | Where-Object { -not $seen[$_] }) {
    $version = ($links[$name].Link.BaseName -split '-')[-1] -split '\.'
    '<Item><Name Value="{0}"/><Version Major="{1}" Minor="{2}"/><Filename Value="{3}"/></Item>' -f `
        $name, $version[0], $version[1], [Security.SecurityElement]::Escape($links[$name].File)
}
$numero = 0
$itens = $itens | ForEach-Object { $numero++; $_ -replace '(</?)Item>', "`${1}Item$numero>" }
[IO.File]::WriteAllText("$conf\packagefiles.xml",
    "<?xml version=`"1.0`" encoding=`"UTF-8`"?>`n<CONFIG><UserPkgLinks Version=`"3`" Count=`"$numero`">$($itens -join '')</UserPkgLinks></CONFIG>")
$env:PASCRAFT_FPC = "$Destino\$fpc"
# A impressão pede estas para compilar, e não para usar
$soagora = 'cairo', 'gtk2' | ForEach-Object { "$Destino\$fpc\units\$alvo32\$_" }
foreach ($folder in $soagora) { Copy-Folder "$Fpc32\units\$alvo32\$(Split-Path $folder -Leaf)" $folder }
$antes = $env:Path
$env:Path = "$Destino\$bin;$env:SystemRoot\System32"
try {
    foreach ($name in $prontos) {
        $file = $links[$name.ToLower()].File.Replace($Lazarus, $Destino)
        $log = & "$Lazarus\lazbuild.exe" "--lazarusdir=$Destino" "--pcp=$conf" "--compiler=$Destino\$bin\fpc.exe" `
            '--cpu=i386' '--os=win32' '--ws=win32' '--quiet' $file 2>&1
        if ($LASTEXITCODE) { throw "O pacote $name não compilou para 32 bits:`n$($log | Select-Object -Last 15 | Out-String)" }
    }
}
finally {
    $env:Path = $antes
    Remove-Item $soagora -Recurse -Force
    Remove-Item Env:PASCRAFT_FPC
}

$source = "$Pasta\source"
New-Item -ItemType Directory -Force "$source\componentes" | Out-Null
if (Test-Path "$Pasta\compilador") { Remove-Item "$Pasta\compilador" -Recurse -Force }
Move-Item "$Destino\fpc" "$Pasta\compilador"
# Os pacotes vão para junto dos da IDE, que podem já estar lá
$pacotesProntos = Get-ChildItem "$Destino\components" -Directory
foreach ($parte in $pacotesProntos) {
    $lugar = "$source\componentes\$($parte.Name)"
    if (Test-Path $lugar) { Remove-Item $lugar -Recurse -Force }
    Move-Item $parte.FullName $lugar
}
Remove-Item "$Destino\components" -Recurse -Force
# A LCL, a lista dos pacotes, os ícones e as licenças
foreach ($parte in Get-ChildItem $Destino) {
    $lugar = "$source\$($parte.Name)"
    if (Test-Path $lugar) { Remove-Item $lugar -Recurse -Force }
    Move-Item $parte.FullName $lugar
}
Remove-Item $Destino

$size = (Get-ChildItem "$Pasta\compilador", $source -Recurse -File | Measure-Object Length -Sum)
"{0}: {1:N0} MB em {2:N0} arquivos, {3} pacotes" -f $Pasta, ($size.Sum / 1MB), $size.Count, (Get-ChildItem "$source\packager\globallinks").Count
