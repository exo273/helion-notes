#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
base="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin/niva-docs"
id=io.local.NivaDocs
mkdir -p "$base/niva-docs/engines"
cp -R engines/assets engines/licenses "$base/niva-docs/engines/"
install -Dm755 ejemplos.sh "$HOME/.local/bin/niva-ejemplos"
install -Dm755 niva-docs "$bin"
install -Dm644 niva-docs.svg "$base/icons/hicolor/scalable/apps/$id.svg"
if [[ -d "$base/icons/TahoeFino/scalable/apps" ]]; then
  install -Dm644 niva-docs.svg "$base/icons/TahoeFino/scalable/apps/$id.svg"
  gtk-update-icon-cache -f "$base/icons/TahoeFino"
fi
mkdir -p "$base/applications"
cat > "$base/applications/$id.desktop" <<DESKTOP
[Desktop Entry]
Name=Niva Docs
GenericName=Editor de notas
Comment=Escribe y organiza tus documentos
Type=Application
Exec="$bin"
Icon=$id
Terminal=false
Categories=Office;
Keywords=notas;documentos;escritura;notes;
StartupNotify=true
StartupWMClass=$id
DESKTOP
old="$base/applications/io.local.Liria.desktop"
if test -f "$old" && grep -Fxq 'Name=Liria' "$old" && grep -Fxq "Exec=\"$HOME/.local/bin/liria\"" "$old"; then
  mkdir -p "$base/liria"
  backup=$(mktemp -d "$base/liria/respaldo-0.2-XXXXXX")
  if test -f "$base/liria/documentos.json"; then cp -p "$base/liria/documentos.json" "$backup/"; fi
  mv "$old" "$backup/"
  echo "Respaldo en $backup"
fi
if command -v update-desktop-database >/dev/null; then update-desktop-database "$base/applications"; fi
if test -f "$base/icons/hicolor/icon-theme.cache"; then gtk-update-icon-cache -ft "$base/icons/hicolor"; fi
echo "Niva Docs instalado en $bin"
