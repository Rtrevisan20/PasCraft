#!/bin/sh
# Compila um programa do protótipo com o Free Pascal que vem com a IDE.
# Uso: sh lmx/compilar.sh LmxBench. O resultado vai para target/temp/lmx, onde fica a DLL do Skia.
cd "$(dirname "$0")/.." || exit 1
P=target/release/pascal
export PASCRAFT_FPC="$(pwd -W)/$P/fpc/3.2.4"
export PATH="$PWD/$P/fpc/3.2.4/bin/x86_64-win64:$PATH"
mkdir -p target/temp/lmx/units
"$P/fpc/3.2.4/bin/x86_64-win64/fpc.exe" -MObjFPC -Scghi -O2 ${LMX_DEBUG:--Xs} -FcUTF8 -vew -l- \
  -Fulmx -Fucomponentes "-Fu$P/lcl/units/x86_64-win64" "-Fu$P/lcl/units/x86_64-win64/win32" \
  "-Fu$P/components/lazutils/lib/x86_64-win64" "-Fu$P/components/freetype/lib/x86_64-win64" \
  -FUtarget/temp/lmx/units -FEtarget/temp/lmx "lmx/$1.lpr"
