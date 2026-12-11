#!/usr/bin/env bash
# Monta em dist/ o zip de uma plataforma, depois do `cargo build --release`. O workflow Publicar o
# usa; também roda à mão.
#
#   bash pacote/empacotar.sh linux-x86_64 | windows-x86_64 | macos-universal
#
# O de macOS junta os binários de aarch64-apple-darwin e x86_64-apple-darwin, então roda só num Mac.
set -euo pipefail
cd "$(dirname "$0")/.."

plataforma=${1:?informe a plataforma: linux-x86_64, windows-x86_64 ou macos-universal}
versao=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
nome=tpsimulator-$versao-$plataforma
pasta=dist/$nome

rm -rf "$pasta" "$pasta.zip"
mkdir -p "$pasta/exemplos" "$pasta/licencas"

case $plataforma in
    linux-*)
        install -m 755 target/release/tpsimulator "$pasta/"
        ;;
    windows-*)
        cp target/release/tpsimulator.exe "$pasta/"
        ;;
    macos-*)
        app=$pasta/TPSimulator.app
        mkdir -p "$app/Contents/MacOS"
        lipo -create -output "$app/Contents/MacOS/tpsimulator" \
            target/aarch64-apple-darwin/release/tpsimulator \
            target/x86_64-apple-darwin/release/tpsimulator
        sed "s/@VERSAO@/$versao/g" pacote/Info.plist > "$app/Contents/Info.plist"
        # Assinatura local, sem certificado da Apple: sem nenhuma, os Macs com Apple Silicon não
        # abrem o app.
        codesign --force --sign - "$app"
        ;;
    *)
        echo "plataforma desconhecida: $plataforma" >&2
        exit 1
        ;;
esac

cp pacote/LEIAME.md "$pasta/"
cp tests/fixtures/texto/cupom.bin tests/fixtures/texto/codigos.bin tests/fixtures/texto/bematech.bin \
    "$pasta/exemplos/"
cp LICENSE "$pasta/licencas/TPSimulator.txt"
cp fontes/OFL.TXT "$pasta/licencas/fonte-Terminus.txt"
cp fontes/pdf417-LICENSE.txt "$pasta/licencas/tabela-PDF417.txt"

cd dist
if [[ $plataforma == windows-* ]]; then
    7z a -tzip -bso0 "$nome.zip" "$nome"
else
    # -y guarda links como links, -X deixa de fora dono e grupo dos arquivos.
    zip -qrXy "$nome.zip" "$nome"
fi
echo "dist/$nome.zip"
