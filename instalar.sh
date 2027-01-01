#!/bin/sh
# Instala clearIt solo para tu usuario, sin sudo.
#   curl -fsSL https://raw.githubusercontent.com/anidroid1184/clearIt/main/instalar.sh | sh
#   … | sh -s -- quitar      para desinstalar
set -eu
BIN="$HOME/.local/bin"
DATOS="${XDG_DATA_HOME:-$HOME/.local/share}"
APP="$DATOS/applications/clearit.desktop"
ICONOS="$DATOS/icons/hicolor"

if [ "${1:-}" = quitar ]; then
    rm -f "$BIN/clearit" "$APP" "$ICONOS/256x256/apps/clearit.png" "$ICONOS/scalable/apps/clearit.svg"
    echo "clearIt se quitó. Tus archivos y tu papelera quedan igual."
    exit 0
fi

[ "$(uname -s)" = Linux ] || { echo "clearIt es para Linux (probado en Ubuntu)." >&2; exit 1; }
case "$(uname -m)" in
    x86_64 | aarch64) ;;
    *) echo "No hay descarga para $(uname -m). Compílalo con cargo: mira el README." >&2; exit 1 ;;
esac

T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
AQUI=$(dirname "$0")
if [ -f "$AQUI/clearit" ]; then
    cp "$AQUI/clearit" "$AQUI/clearit.desktop" "$AQUI/clearit.png" "$AQUI/clearit.svg" "$T/"
else
    BASE="https://raw.githubusercontent.com/anidroid1184/clearIt/descargas"
    PAQ="clearit-linux-$(uname -m).tar.gz"
    echo "Descargando clearIt…"
    curl -fsSL "$BASE/$PAQ" -o "$T/$PAQ"
    curl -fsSL "$BASE/$PAQ.sha256" -o "$T/$PAQ.sha256"
    (cd "$T" && sha256sum -c --quiet "$PAQ.sha256")
    tar -xzf "$T/$PAQ" -C "$T" --strip-components=1
fi

install -Dm755 "$T/clearit" "$BIN/clearit"
install -Dm644 "$T/clearit.png" "$ICONOS/256x256/apps/clearit.png"
install -Dm644 "$T/clearit.svg" "$ICONOS/scalable/apps/clearit.svg"
mkdir -p "$(dirname "$APP")"
sed "s|^Exec=clearit|Exec=\"$BIN/clearit\"|" "$T/clearit.desktop" > "$APP"
update-desktop-database "$DATOS/applications" 2>/dev/null || true

echo "Listo: $("$BIN/clearit" --version)"
echo "Búscalo como «clearIt» entre tus aplicaciones."
case ":$PATH:" in *":$BIN:"*) ;; *) echo "Para usarlo desde la terminal, cierra sesión y vuelve a entrar (falta $BIN en el PATH)." ;; esac
