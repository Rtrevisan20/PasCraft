#!/bin/sh
# Baixa a DLL do Skia do pacote oficial do SkiaSharp e confere o conteúdo. São 13 MB, e por
# isso ela não fica no Git.
set -e
cd "$(dirname "$0")"
V=4.159.0
curl -sSfL -o skia.zip "https://api.nuget.org/v3-flatcontainer/skiasharp.nativeassets.win32/$V/skiasharp.nativeassets.win32.$V.nupkg"
unzip -q -o -j skia.zip runtimes/win-x64/native/libSkiaSharp.dll LICENSE.txt THIRD-PARTY-NOTICES.txt -d baixado
rm skia.zip
echo "9f01058a37f223fd03ce5e25cdf7a7d986ea5421cc6f291dc27520e646138a44  baixado/libSkiaSharp.dll" | sha256sum -c -
mv baixado/libSkiaSharp.dll libSkiaSharp.dll
# Vai junto com a DLL para a pasta de cada programa
cat baixado/LICENSE.txt baixado/THIRD-PARTY-NOTICES.txt > libSkiaSharp.LICENSE.txt
rm -r baixado
