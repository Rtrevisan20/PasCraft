#!/bin/bash
# A parte do montar-linux.ps1 que roda no WSL (pede gcc-mingw-w64-x86-64, make, curl e binutils).
# $1: a pasta que recebe o ligador e o montador do GNU feitos para Windows, e os nomes que as
# bibliotecas de sistema do Linux exportam.
set -e
destino="$1"
versao=2.44
soma=ce2017e059d63e67ddb9240e9d4ec49c2893605035cd60e92ad53177f4377237
mkdir -p "$destino" ~/pascraft-ld
for lib in libc.so.6 libm.so.6 libdl.so.2 libpthread.so.0 librt.so.1 libutil.so.1; do
    # T, W e i são funções; B, D, R e V, variáveis
    nm -D --defined-only --without-symbol-versions "/lib/x86_64-linux-gnu/$lib" |
        awk '$2 ~ /^[TWi]$/ { print $3, "function" } $2 ~ /^[BDRV]$/ { print $3, "object" }' |
        sort -u -k1,1 > "$destino/$lib.txt"
done
[ -f "$destino/ld.exe" ] && [ -f "$destino/as.exe" ] && exit 0
cd ~/pascraft-ld
if ! command -v make > /dev/null; then # sem senha: só baixa e abre o pacote
    apt-get download make > /dev/null 2>&1 && dpkg -x make_*.deb make
    export PATH="$PWD/make/usr/bin:$PATH"
fi
[ -f binutils-$versao.tar.xz ] || curl -sSfLO https://ftp.gnu.org/gnu/binutils/binutils-$versao.tar.xz
echo "$soma  binutils-$versao.tar.xz" | sha256sum -c --quiet
rm -rf binutils-$versao obra && tar xf binutils-$versao.tar.xz && mkdir obra && cd obra
../binutils-$versao/configure --host=x86_64-w64-mingw32 --target=x86_64-linux-gnu \
    --enable-targets=i686-linux-gnu --disable-nls --disable-plugins --disable-gdb --disable-gprof \
    --disable-gprofng --disable-gold --disable-shared --disable-werror --without-zstd \
    MAKEINFO=true CFLAGS="-O2 -s" LDFLAGS=-static > configure.log 2>&1
make -j4 MAKEINFO=true all-ld all-gas > make.log 2>&1
cp ld/ld-new.exe "$destino/ld.exe"
cp gas/as-new.exe "$destino/as.exe"
cp ../binutils-$versao/COPYING3 "$destino/COPYING3"
