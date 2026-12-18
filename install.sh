#!/usr/bin/env bash
# One-command setup for indesignmcp (macOS / Linux):
#   1. Builds the headless engine (designcraft-cli) from the bundled source
#   2. Prints the MCP config to paste into your agent's config
#
# Usage:
#   ./install.sh                # build + show config
#   ./install.sh --skip-build   # reuse an existing build
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENGINE_DIR="$REPO_ROOT/designcraft"
BIN="$ENGINE_DIR/target/release/designcraft-cli"
ROOT="${ROOT:-$PWD}"

echo "== indesignmcp installer =="

if [[ "${1:-}" != "--skip-build" ]]; then
  if ! command -v cargo >/dev/null 2>&1; then
    echo "Rust toolchain (cargo) not found." >&2
    echo "Install it first:  https://rustup.rs  (curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh)" >&2
    echo "Then re-run ./install.sh" >&2
    exit 1
  fi
  echo "[1/2] Building designcraft-cli (release) - first run takes 10-30 minutes..."
  (cd "$ENGINE_DIR" && cargo build --release -p designcraft-cli)
else
  echo "[1/2] Build skipped (--skip-build)"
fi

if [[ ! -x "$BIN" ]]; then
  echo "Build output not found: $BIN" >&2
  exit 1
fi
echo "[2/2] Engine ready: $BIN"

echo
echo "Paste this into your agent's MCP config:"
echo
echo "  OpenCode (~/.config/opencode/opencode.json -> mcp.servers):"
cat <<EOF
    "indesignmcp": {
      "type": "local",
      "command": ["$BIN", "mcp", "--automation-read-root", "$ROOT", "--automation-write-root", "$ROOT"],
      "cwd": "$REPO_ROOT",
      "enabled": true
    }
EOF
echo
echo "  Claude Code:"
echo "    claude mcp add indesignmcp -- $BIN mcp --automation-read-root $ROOT --automation-write-root $ROOT"
echo
echo "Done! Restart your agent and ask it to create a document + render_page."
