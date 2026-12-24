#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "Building Imhotep Native Studio (release)..."
cargo build --release --bin imhotep

OUT_DIR="$ROOT_DIR/artifacts/native-linux-x64"
rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR"

bun install --frozen-lockfile
bun scripts/package-studio.mjs "$ROOT_DIR/target/release/imhotep" "$OUT_DIR"
chmod +x "$OUT_DIR/imhotep"
cp "$ROOT_DIR/README.md" "$OUT_DIR/README.md"

cat > "$OUT_DIR/imhotep-mcp.json" <<EOF
{
  "mcpServers": {
    "imhotep": {
      "command": "$OUT_DIR/imhotep",
      "args": ["mcp"]
    }
  }
}
EOF

echo "Packaged native studio at: $OUT_DIR"
echo "Run GUI: $OUT_DIR/imhotep"
echo "Run MCP: $OUT_DIR/imhotep mcp"
