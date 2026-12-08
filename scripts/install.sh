#!/usr/bin/env bash
# Compila la app y la instala para el usuario actual (sin sudo), de modo que
# aparezca en el buscador de aplicaciones de GNOME/KDE como «Tareas».
set -euo pipefail

cd "$(dirname "$0")/.."

APP_ID="tasks_app"
BIN_DIR="$HOME/.local/bin"
ICON_DIR="$HOME/.local/share/icons/hicolor/scalable/apps"
DESKTOP_DIR="$HOME/.local/share/applications"

# cargo puede no estar en el PATH si la terminal se abrió antes de instalar Rust.
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

echo "==> Compilando (release)…"
cargo build --release

echo "==> Instalando binario en $BIN_DIR/$APP_ID"
install -Dm755 "target/release/$APP_ID" "$BIN_DIR/$APP_ID"

echo "==> Instalando icono"
install -Dm644 assets/icon.svg "$ICON_DIR/$APP_ID.svg"

echo "==> Creando lanzador $DESKTOP_DIR/$APP_ID.desktop"
mkdir -p "$DESKTOP_DIR"
cat > "$DESKTOP_DIR/$APP_ID.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Tareas
GenericName=Gestor de tareas
Comment=Tareas y subtareas en archivos Markdown
Exec=$BIN_DIR/$APP_ID
Icon=$APP_ID
Terminal=false
Categories=Office;ProjectManagement;
Keywords=tareas;tasks;todo;pendientes;productividad;
StartupWMClass=$APP_ID
StartupNotify=true
EOF

# Refrescar cachés (si las herramientas existen; no es obligatorio).
command -v update-desktop-database >/dev/null && update-desktop-database "$DESKTOP_DIR" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$HOME/.local/share/icons/hicolor" || true

echo "Listo. Busca «Tareas» en el buscador de aplicaciones."
