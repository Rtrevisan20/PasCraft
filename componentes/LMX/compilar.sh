#!/bin/sh
# Compila um programa de testes do LMX com o Free Pascal que vem com a IDE.
# Uso: sh componentes/LMX/compilar.sh LMXBench. O resultado vai para target/temp/lmx.
cd "$(dirname "$0")/../.." || exit 1
P=target/release/compilador/3.2.4
L=target/release/componentes
export PASCRAFT_FPC="$(pwd -W)/$P"
export PATH="$PWD/$P/bin/x86_64-win64:$PATH"
mkdir -p target/temp/lmx/units
cp componentes/LMX/libSkiaSharp.dll target/temp/lmx/
"$P/bin/x86_64-win64/fpc.exe" -MObjFPC -Scghi -O2 ${LMX_DEBUG:--Xs} -FcUTF8 -vew -l- \
  -Fucomponentes/LMX -Fucomponentes/CraftDAC -Fucomponentes/PasCraftUI "-Fu$L/LCL/units/x86_64-win64" "-Fu$L/LCL/units/x86_64-win64/win32" \
  "-Fu$L/Lazarus/components/lazutils/lib/x86_64-win64" "-Fu$L/Lazarus/components/freetype/lib/x86_64-win64" \
  -FUtarget/temp/lmx/units -FEtarget/temp/lmx "componentes/LMX/testes/$1.lpr"
