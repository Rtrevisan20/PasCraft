<#
  Compila em target\fpc32 o Free Pascal de 32 bits, a partir do código oficial. O montar-pascal.ps1
  o põe ao lado do de 64 bits, para a IDE gerar programas dos dois.
  O Free Pascal de 64 bits não faz contas de 80 bits (Extended), e o de 32 bits precisa delas. Por
  isso são três passos: um compilador de 64 bits que as imita, o de 32 bits feito por ele e, com esse,
  o resto.
  -Codigo: a pasta fpcsrc do pacote fpcbuild. Ela é copiada, e não muda.
  -Fpc: a pasta bin do Free Pascal de 64 bits da mesma versão, com o make.
#>
param(
    [string]$Versao = '3.2.4',
    [string]$Codigo = "C:\fpcbuild-$Versao\fpcsrc",
    [string]$Fpc = "C:\Lazarus-fpc324\fpc\$Versao\bin\x86_64-win64",
    [string]$Destino = (Join-Path (Split-Path $PSScriptRoot) 'target\fpc32')
)
$ErrorActionPreference = 'Stop'
$obra = "$Destino-obra"
foreach ($folder in $obra, $Destino) { if (Test-Path $folder) { Remove-Item $folder -Recurse -Force } }
robocopy $Codigo "$obra\src" /E /MT:8 /NFL /NDL /NP /NJH /NJS /R:2 /W:1 | Out-Null
if ($LASTEXITCODE -ge 8) { throw 'A cópia do código falhou.' }
New-Item -ItemType Directory -Force "$obra\a", "$obra\b" | Out-Null

# Só as ferramentas do Free Pascal: um sh no PATH mudaria os Makefiles
$antes = $env:Path
$env:Path = "$Fpc;$env:SystemRoot\System32"
$passo = 0
function Step([string]$Program, [string[]]$Options) {
    $script:passo++
    & $Program @Options *> "$obra\$script:passo.log"
    if ($LASTEXITCODE) { throw "O passo $script:passo falhou. Veja $obra\$script:passo.log" }
}
try {
    $src = "$obra\src".Replace('\', '/')
    $de64 = "$Fpc\ppcx64.exe".Replace('\', '/')
    $cruzado = "$obra\ppcross386.exe".Replace('\', '/')
    $de32 = "$obra\ppc386.exe".Replace('\', '/')
    $comuns = '-n', '-Ur', '-Xs', '-O2', '-Fui386', '-Fusystems', '-Fux86', '-Fii386', '-Fix86', '-di386', '-dRELEASE',
        '-dGDB', '-dBROWSERLOG'
    Step make @('-C', "$src/rtl", 'clean', "PP=$de64")
    Step make @('-C', "$src/rtl", 'all', "PP=$de64", 'OPT=-dFPC_SOFT_FPUX80')
    Push-Location "$obra\src\compiler"
    Step $de64 ($comuns + '-dFPC_SOFT_FPUX80', '-Fu../rtl/units/x86_64-win64', '-FU../../a', "-o$cruzado", 'pp.pas')
    Step make @('-C', "$src/rtl", 'all', 'CPU_TARGET=i386', 'OS_TARGET=win32', "PP=$cruzado")
    Step $cruzado ($comuns + '-Twin32', '-Fu../rtl/units/i386-win32', '-FU../../b', "-o$de32", 'pp.pas')
    Set-Location "$obra\src"
    $opcoes = "PP=$de32", "FPC=$de32", 'OVERRIDEVERSIONCHECK=1'
    Step make (@('all') + $opcoes)
    Step make (@('install') + $opcoes + "INSTALL_PREFIX=$($Destino.Replace('\', '/'))")
}
finally {
    $env:Path = $antes
    while ((Get-Location -Stack).Count) { Pop-Location }
}
$feito = & "$Destino\bin\i386-win32\ppc386.exe" -iVTPTO
if ($feito -ne "$Versao i386 win32") { throw "O compilador feito é outro: $feito" }
Remove-Item $obra -Recurse -Force
"$Destino`: Free Pascal $feito"
