#!/usr/bin/env bash
# Install a per-user launchd agent for the local kairo-ai inference server.
#
# Usage:
#   ./tools/install_kairo_ai_launch_agent.sh
#   KAIRO_AI_REPO=/path/to/kairo-ai ./tools/install_kairo_ai_launch_agent.sh

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
KAIRO_AI_REPO="${KAIRO_AI_REPO:-$(cd "$REPO_ROOT/../kairo-ai" && pwd)}"
ARTIFACT_DIR="${ARTIFACT_DIR:-$KAIRO_AI_REPO/artifacts/rnnt-trf-v2}"
UV_BIN="${UV_BIN:-$(command -v uv)}"
HOST="${HOST:-127.0.0.1}"
PORT="${PORT:-8765}"
BEAM_WIDTH="${BEAM_WIDTH:-5}"
EXPANSION_WIDTH="${EXPANSION_WIDTH:-5}"
LABEL="dev.kairo.ai-server"
PLIST="$HOME/Library/LaunchAgents/$LABEL.plist"
CONFIG_DIR="$HOME/.config/kairo"
REMOTE_URL="http://$HOST:$PORT/convert"

if [[ ! -d "$KAIRO_AI_REPO" ]]; then
    echo "kairo-ai repo not found: $KAIRO_AI_REPO" >&2
    exit 1
fi
if [[ ! -d "$ARTIFACT_DIR" ]]; then
    echo "artifact dir not found: $ARTIFACT_DIR" >&2
    exit 1
fi
if [[ -z "$UV_BIN" || ! -x "$UV_BIN" ]]; then
    echo "uv not found. Set UV_BIN=/absolute/path/to/uv and retry." >&2
    exit 1
fi

mkdir -p "$HOME/Library/LaunchAgents" "$CONFIG_DIR" "$CONFIG_DIR/logs"
printf '%s\n' "$REMOTE_URL" > "$CONFIG_DIR/remote_backend_url"

cat > "$PLIST" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>$LABEL</string>
  <key>WorkingDirectory</key>
  <string>$KAIRO_AI_REPO</string>
  <key>ProgramArguments</key>
  <array>
    <string>$UV_BIN</string>
    <string>run</string>
    <string>python</string>
    <string>$REPO_ROOT/tools/kairo_ai_server.py</string>
    <string>--artifact-dir</string>
    <string>$ARTIFACT_DIR</string>
    <string>--host</string>
    <string>$HOST</string>
    <string>--port</string>
    <string>$PORT</string>
    <string>--beam-width</string>
    <string>$BEAM_WIDTH</string>
    <string>--expansion-width</string>
    <string>$EXPANSION_WIDTH</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>StandardOutPath</key>
  <string>$CONFIG_DIR/logs/ai-server.out.log</string>
  <key>StandardErrorPath</key>
  <string>$CONFIG_DIR/logs/ai-server.err.log</string>
</dict>
</plist>
EOF

launchctl bootout "gui/$(id -u)" "$PLIST" 2>/dev/null || true
launchctl bootstrap "gui/$(id -u)" "$PLIST"
launchctl kickstart -k "gui/$(id -u)/$LABEL"

cat <<EOF
Installed $LABEL
  plist:  $PLIST
  config: $CONFIG_DIR/remote_backend_url
  url:    $REMOTE_URL

Check:
  curl http://$HOST:$PORT/health
EOF
