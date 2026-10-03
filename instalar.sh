#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
base="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin/meridian-notes"
id=io.github.exo273.MeridianNotes
mkdir -p "$base/meridian-notes/engines"
cp -R engines/assets engines/licenses "$base/meridian-notes/engines/"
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
# Keep existing MCP clients working and preserve the position in GNOME favorites.
previous="$base/applications/io.local.NivaDocs.desktop"
legacy="$HOME/.local/bin/niva-docs"
if [[ -f "$previous" ]] && grep -Fxq 'Name=Niva Docs' "$previous" && grep -Fxq "Exec=\"$legacy\"" "$previous"; then
  backup=$(mktemp -d "$base/meridian-notes/antes-meridian-XXXXXX")
  cp -p "$previous" "$backup/"
  if [[ -f "$legacy" && ! -L "$legacy" ]]; then
    cp -p "$legacy" "$backup/"
    ln -sfn meridian-notes "$legacy"
  fi
  if command -v gsettings >/dev/null && favorites=$(gsettings get org.gnome.shell favorite-apps 2>/dev/null); then
    if [[ "$favorites" == *"'io.local.NivaDocs.desktop'"* && "$favorites" != *"'$id.desktop'"* ]]; then
      gsettings set org.gnome.shell favorite-apps "${favorites/io.local.NivaDocs.desktop/$id.desktop}"
    fi
  fi
  rm "$previous"
  echo "Respaldo de Niva Docs en $backup"
fi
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
echo "Meridian Notes instalado en $bin"
