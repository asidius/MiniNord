#!/bin/sh
# Installs Ollama for this graphics card from the official repos and downloads Mini's model.
set -e
model=$(jq -r '.model // empty' "$HOME/.config/omarchy/mininord-chat.json" 2>/dev/null || true)
model=${model:-qwen3.5:4b}
if ! command -v ollama >/dev/null; then
  if lspci | grep -Ei 'vga|3d|display' | grep -qi nvidia; then pkg=ollama-cuda
  elif lspci | grep -Ei 'vga|3d|display' | grep -Eqi 'amd|ati '; then pkg=ollama-rocm
  else pkg=ollama
  fi
  echo "Installing $pkg..."
  sudo pacman -S --needed "$pkg"
fi
sudo systemctl enable --now ollama.service
for _ in 1 2 3 4 5 6 7 8 9 10; do
  ollama list >/dev/null 2>&1 && break
  sleep 1
done
echo "Downloading $model (about 3-4 GB)..."
ollama pull "$model"
echo "Mini is ready."
