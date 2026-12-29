#!/bin/sh
# Instala Gemini Flotante: compila, copia binario/lanzador, autoinicio y atajo GNOME.
set -eu
cd "$(dirname "$0")"
cargo build --release
mkdir -p ~/.local/bin ~/.local/share/applications ~/.config/autostart
install -m 755 target/release/gemini-flotante ~/.local/bin/gemini-flotante
install -m 644 data/com.reoxlab.GeminiFlotante.desktop ~/.local/share/applications/
cp ~/.local/share/applications/com.reoxlab.GeminiFlotante.desktop ~/.config/autostart/
# Atajo global Ctrl+Space en GNOME (vía soportada en Wayland).
BASE=org.gnome.settings-daemon.plugins.media-keys
RUTA=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/gemini-flotante/
ACTUALES=$(gsettings get $BASE custom-keybindings)
case "$ACTUALES" in
  *gemini-flotante*) ;;
  "@as []") gsettings set $BASE custom-keybindings "['$RUTA']" ;;
  *) gsettings set $BASE custom-keybindings "$(echo "$ACTUALES" | sed "s/]$/, '$RUTA']/")" ;;
esac
gsettings set $BASE.custom-keybinding:$RUTA name 'Gemini Flotante'
gsettings set $BASE.custom-keybinding:$RUTA command "$HOME/.local/bin/gemini-flotante --toggle"
gsettings set $BASE.custom-keybinding:$RUTA binding '<Control>space'
echo "Listo: Ctrl+Space abre y esconde Gemini Flotante."
