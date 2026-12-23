#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

export PATH="$HOME/.cargo/bin:$PATH"
BUILD_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/imhotep-release}"

echo "1/4 Compilando Imhotep Studio em modo release..."
CARGO_TARGET_DIR="$BUILD_DIR" cargo build --release --bin imhotep

BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/scalable/apps"
DATA_DIR="$HOME/.local/share/imhotep"

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR" "$DATA_DIR"

echo "2/4 Instalando binário em $BIN_DIR/imhotep..."
cp "$BUILD_DIR/release/imhotep" "$BIN_DIR/imhotep"
chmod +x "$BIN_DIR/imhotep"

echo "3/4 Instalando ícone vetorial..."
cat > "$ICON_DIR/imhotep.svg" <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <defs>
    <linearGradient id="bg" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#1D6CF2"/>
      <stop offset="100%" stop-color="#4F46E5"/>
    </linearGradient>
  </defs>
  <rect x="8" y="8" width="112" height="112" rx="28" fill="url(#bg)"/>
  <path d="M40 44h48M40 84h48M48 34v60M80 34v60" stroke="#FFFFFF" stroke-width="7" stroke-linecap="round"/>
  <circle cx="64" cy="64" r="9" fill="#FFFFFF"/>
</svg>
EOF

echo "4/4 Registrando atalho no menu de aplicativos..."
cat > "$APP_DIR/imhotep.desktop" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=Imhotep Studio
GenericName=Design Editor
Comment=Editor de design vetorial nativo em Rust com GPU Vello e MCP
Exec=$BIN_DIR/imhotep --data-dir $DATA_DIR
Icon=imhotep
Terminal=false
Categories=Graphics;2DGraphics;VectorGraphics;Development;
StartupNotify=true
StartupWMClass=imhotep
EOF

chmod +x "$APP_DIR/imhotep.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo ""
echo "Imhotep Studio instalado com sucesso!"
echo "- Menu de aplicativos: procure por 'Imhotep Studio' e fixe na barra/dock"
echo "- Terminal: $BIN_DIR/imhotep (ou 'imhotep mcp' para agentes)"
echo "- Projetos salvos em: $DATA_DIR"
