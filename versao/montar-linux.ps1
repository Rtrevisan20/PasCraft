<#
  Compila o que falta para gerar no Windows programas de Linux, de 64 e de 32 bits, e põe ao lado do
  compilador que o montar-pascal.ps1 já deixou em -Destino.
  São quatro peças: um compilador para Linux de 64 bits, o ligador do GNU, as units prontas e as
  bibliotecas do sistema. O compilador é um programa de 32 bits porque o Linux faz contas de 80 bits, e
  no Windows elas só existem em 32: feito em 64, ele gravava errado as constantes Extended e Currency.
  Destas vão só os nomes: o programa usa as de verdade, do Linux em que rodar.
  -Codigo e -Fpc: como no montar-fpc32.ps1. Pede o WSL, para o ligador.
#>
param(
    [string]$Versao = '3.2.4',
    [string]$Codigo = "C:\fpcbuild-$Versao\fpcsrc",
    [string]$Fpc = "C:\Lazarus-fpc324\fpc\$Versao\bin\x86_64-win64",
    [string]$Destino = (Join-Path (Split-Path $PSScriptRoot) "target\release\compilador\$Versao"),
    [string]$Obra = (Join-Path (Split-Path $PSScriptRoot) 'target\temp\fpc-linux')
)
$ErrorActionPreference = 'Stop'
# Os pacotes que fazem sentido num programa de Linux. Os outros são de bibliotecas que ninguém usa daqui
$pacotes = 'rtl-console', 'rtl-extra', 'rtl-generics', 'rtl-objpas', 'rtl-unicode', 'fcl-base', 'fcl-db', 'fcl-extra',
    'fcl-fpcunit', 'fcl-hash', 'fcl-image', 'fcl-json', 'fcl-net', 'fcl-passrc', 'fcl-pdf', 'fcl-process', 'fcl-registry',
    'fcl-res', 'fcl-stl', 'fcl-web', 'fcl-xml', 'hash', 'paszlib', 'pasjpeg', 'regexpr', 'sqlite', 'postgres', 'mysql',
    'ibase', 'oracle', 'odbc', 'dblib', 'openssl', 'pthreads', 'symbolic', 'unzip', 'zlib', 'libtar', 'iconvenc', 'uuid'
$win = "$Destino\bin\x86_64-win64"
foreach ($folder in "$Obra\src", "$Obra\a", "$Obra\bin") { if (Test-Path $folder) { Remove-Item $folder -Recurse -Force } }
New-Item -ItemType Directory -Force "$Obra\src", "$Obra\a", "$Obra\bin", "$Obra\gnu" | Out-Null
foreach ($part in 'rtl', 'compiler', 'packages') {
    robocopy "$Codigo\$part" "$Obra\src\$part" /E /MT:8 /NFL /NDL /NP /NJH /NJS /R:2 /W:1 | Out-Null
    if ($LASTEXITCODE -ge 8) { throw 'A cópia do código falhou.' }
}

function Get-WslPath([string]$Path) { '/mnt/' + $Path.Substring(0, 1).ToLower() + $Path.Substring(2).Replace('\', '/') }
wsl.exe -- bash (Get-WslPath "$PSScriptRoot\montar-linux.sh") (Get-WslPath "$Obra\gnu")
if ($LASTEXITCODE) { throw 'O ligador do GNU não compilou no WSL.' }

$antes = $env:Path
# Só as ferramentas do Free Pascal: um sh no PATH mudaria os Makefiles
$env:Path = "$Obra\bin;$Fpc;$env:SystemRoot\System32"
$passo = 0
function Step([string]$Program, [string[]]$Options) {
    $script:passo++
    & $Program @Options *> "$Obra\$script:passo.log"
    if ($LASTEXITCODE) { throw "O passo $script:passo falhou. Veja $Obra\$script:passo.log" }
}
try {
    $src = "$Obra\src".Replace('\', '/')
    $de32 = "$win\ppcross386.exe".Replace('\', '/')
    $cruzado = "$Obra\ppcrossx64.exe".Replace('\', '/')
    Push-Location "$Obra\src\compiler"
    Step $de32 @('-n', '-Twin32', '-Ur', '-Xs', '-O2', '-Fux86_64', '-Fusystems', '-Fux86', '-Fix86_64', '-Fix86', '-dx86_64',
        '-dRELEASE', '-dGDB', '-dBROWSERLOG', "-Fu$Destino/units/i386-win32/*", '-FU../../a', "-o$cruzado", 'pp.pas')
    Pop-Location
    Copy-Item $cruzado $win -Force

    foreach ($cpu in 'x86_64', 'i386') {
        $alvo = "$cpu-linux"
        $compilador = $cpu -eq 'i386' ? "$win\ppcross386.exe".Replace('\', '/') : $cruzado
        foreach ($tool in 'ld', 'as') { Copy-Item "$Obra\gnu\$tool.exe" "$Obra\bin\$alvo-$tool.exe" }
        $opcoes = "CPU_TARGET=$cpu", 'OS_TARGET=linux', "PP=$compilador", 'OPT=-Xs -O2'
        Step make (@('-C', "$src/rtl", 'all') + $opcoes)
        Step make (@('-C', "$src/packages", 'all', 'FPMAKEOPT=-T 4', 'OVERRIDEVERSIONCHECK=1') + $opcoes)

        foreach ($folder in "$Destino\units\$alvo", "$Destino\lib\$alvo", "$Destino\bin\$alvo") {
            if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
            New-Item -ItemType Directory $folder | Out-Null
        }
        Copy-Item "$Obra\bin\$alvo-ld.exe", "$Obra\bin\$alvo-as.exe" "$Destino\bin\$alvo"
        Copy-Item "$Obra\gnu\COPYING3" "$Destino\bin\$alvo\COPYING3-binutils.txt"
        Set-Content "$Destino\bin\$alvo\LEIAME-binutils.txt" ('O ld e o as são do GNU Binutils 2.44, sem mudanças, com a ' +
            "licença ao lado. O código: https://ftp.gnu.org/gnu/binutils/binutils-2.44.tar.xz")
        Copy-Item "$Obra\src\rtl\units\$alvo" "$Destino\units\$alvo\rtl" -Recurse
        foreach ($name in $pacotes) {
            $units = "$Obra\src\packages\$name\units\$alvo"
            if (Test-Path $units) { Copy-Item $units "$Destino\units\$alvo\$name" -Recurse } else { "Sem $name em $alvo" }
        }
        Get-ChildItem "$Destino\units\$alvo" -Recurse -Include '*.fpm', 'BuildUnit_*' | Remove-Item

        $bits = $cpu -eq 'i386' ? @('--32', 'elf_i386') : @('--64', 'elf_x86_64')
        # O FPC procura estes ao usar a libc. São do início e do fim de programas em C, e nos dele não há
        # nada para pôr aí: vazios, só evitam o aviso de que faltam
        Set-Content "$Obra\vazio.s" '.section .note.GNU-stack,"",@progbits'
        foreach ($name in 'crti', 'crtbegin', 'crtend', 'crtn') {
            Step "$Obra\bin\$alvo-as.exe" @($bits[0], '-o', "$Destino\lib\$alvo\$name.o", "$Obra\vazio.s")
        }
        foreach ($list in Get-ChildItem "$Obra\gnu\*.txt") {
            $lib = $list.BaseName # libc.so.6
            $lines = @(foreach ($line in Get-Content $list) {
                $name, $kind = $line.Split(' ')
                $section = $kind -eq 'object' ? '.data' : '.text'
                "$section`n.globl $name`n.type $name,@$kind`n.size $name,8`n${name}: .quad 0"
            })
            Set-Content "$Obra\fachada.s" ($lines + '.section .note.GNU-stack,"",@progbits')
            Step "$Obra\bin\$alvo-as.exe" @($bits[0], '-o', "$Obra\fachada.o", "$Obra\fachada.s")
            $so = "$Destino\lib\$alvo\" + $lib.Substring(0, $lib.IndexOf('.so')) + '.so'
            Step "$Obra\bin\$alvo-ld.exe" @('-m', $bits[1], '-shared', '-s', '-soname', $lib, '-o', $so, "$Obra\fachada.o")
        }
    }
}
finally {
    $env:Path = $antes
    while ((Get-Location -Stack).Count) { Pop-Location }
}
foreach ($alvo in 'x86_64-linux', 'i386-linux') {
    $mega = (Get-ChildItem "$Destino\units\$alvo", "$Destino\lib\$alvo", "$Destino\bin\$alvo" -Recurse -File | Measure-Object Length -Sum).Sum / 1MB
    "$alvo`: {0:0} MB" -f $mega
}
