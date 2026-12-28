#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
base="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin/meridian-notes"
id=io.github.exo273.MeridianNotes
mkdir -p "$base/meridian-notes/engines"
cp -R engines/assets engines/licenses "$base/meridian-notes/engines/"
install -Dm644 icons/LICENSE-Lucide "$base/meridian-notes/licenses/Lucide"
install -Dm755 ejemplos.sh "$HOME/.local/bin/meridian-ejemplos"
tmp=$(mktemp "$bin.XXXXXX")
install -m755 meridian-notes "$tmp"
mv -f "$tmp" "$bin"
install -Dm644 meridian-notes.svg "$base/icons/hicolor/scalable/apps/$id.svg"
if [[ -d "$base/icons/TahoeFino/scalable/apps" ]]; then
  install -Dm644 meridian-notes.svg "$base/icons/TahoeFino/scalable/apps/$id.svg"
  gtk-update-icon-cache -f "$base/icons/TahoeFino"
fi
mkdir -p "$base/applications"
cat > "$base/applications/$id.desktop" <<DESKTOP
[Desktop Entry]
Name=Meridian Notes
GenericName=Editor de notas
Comment=Escribe y organiza tus documentos
Type=Application
Exec="$bin"
Icon=$id
Terminal=false
Categories=Office;
Keywords=Meridian;notas;documentos;escritura;notes;
StartupNotify=true
StartupWMClass=$id
DESKTOP
if command -v update-desktop-database >/dev/null; then update-desktop-database "$base/applications"; fi
if test -f "$base/icons/hicolor/icon-theme.cache"; then gtk-update-icon-cache -ft "$base/icons/hicolor"; fi
echo "Meridian Notes instalado en $bin"
