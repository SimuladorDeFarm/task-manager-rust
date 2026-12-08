#!/usr/bin/env bash
# Quita la app del usuario. No toca tus tareas (~/.local/share/tasks_app/).
set -euo pipefail

APP_ID="tasks_app"
rm -fv "$HOME/.local/bin/$APP_ID" \
       "$HOME/.local/share/icons/hicolor/scalable/apps/$APP_ID.svg" \
       "$HOME/.local/share/applications/$APP_ID.desktop"

command -v update-desktop-database >/dev/null && update-desktop-database "$HOME/.local/share/applications" || true
echo "Desinstalado. Tus tareas siguen en ~/.local/share/tasks_app/"
