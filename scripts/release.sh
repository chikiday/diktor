#!/bin/sh
# Собирает файлы для выпуска на GitHub в папку target/dist: архив приложения и его контрольную сумму.
set -e
cd "$(dirname "$0")/.."
sh scripts/build.sh
app=target/release/bundle/macos/Diktor.app
out=target/dist
name=Diktor-macos-arm64.zip
if strings -a "$app/Contents/MacOS/diktor" | grep -q "$HOME"; then
  echo "В приложении остались локальные пути" >&2
  exit 1
fi
rm -rf "$out"
mkdir -p "$out"
ditto -c -k --norsrc --keepParent "$app" "$out/$name"
(cd "$out" && shasum -a 256 "$name" > "$name.sha256")
ls -l "$out"
