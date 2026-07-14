#!/usr/bin/env bash
# Install (or uninstall) a per-user launchd agent that periodically refreshes
# the personalization profile: feedback.jsonl -> profile.json ->
# profile_bias.tsv, via kairo-ai's `python -m user_profile.refresh`.
#
# Mirrors the conventions of tools/install_kairo_ai_launch_agent.sh (same
# plist layout, same $HOME/Library/LaunchAgents install location, same
# KAIRO_AI_REPO env-var override — never hardcode the kairo-ai path).
#
# Usage:
#   ./tools/install_profile_refresh_agent.sh                    # install
#   KAIRO_AI_REPO=/path/to/kairo-ai ./tools/install_profile_refresh_agent.sh
#   ./tools/install_profile_refresh_agent.sh --uninstall        # remove
#   ./tools/install_profile_refresh_agent.sh --dry-run          # print paths only, no filesystem/launchd changes
#
# IMPORTANT: this script only prepares/installs the LaunchAgent plist. It
# does not itself get invoked as part of any automated verification — actual
# `launchctl bootstrap`/`load` is only reached via the (non---dry-run) install
# path below, which a human runs deliberately.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LABEL="dev.kairo.profile-refresh"
PLIST="$HOME/Library/LaunchAgents/$LABEL.plist"
CONFIG_DIR="$HOME/.config/kairo"
INTERVAL="${INTERVAL:-900}" # 15 minutes, in seconds

MODE="install"
for arg in "$@"; do
    case "$arg" in
        --uninstall)
            MODE="uninstall"
            ;;
        --dry-run)
            MODE="dry-run"
            ;;
        -h|--help)
            sed -n '2,17p' "$0"
            exit 0
            ;;
        *)
            echo "unknown argument: $arg" >&2
            exit 1
            ;;
    esac
done

if [[ "$MODE" == "uninstall" ]]; then
    echo "Uninstalling $LABEL"
    echo "  plist: $PLIST"
    launchctl bootout "gui/$(id -u)" "$PLIST" 2>/dev/null || true
    rm -f "$PLIST"
    echo "Done."
    exit 0
fi

KAIRO_AI_REPO="${KAIRO_AI_REPO:-$(cd "$REPO_ROOT/../kairo-ai" 2>/dev/null && pwd || true)}"
UV_BIN="${UV_BIN:-$(command -v uv || true)}"

if [[ "$MODE" == "dry-run" ]]; then
    cat <<EOF
[dry-run] no filesystem or launchd changes will be made.

  label:          $LABEL
  plist path:     $PLIST
  kairo-ai repo:  ${KAIRO_AI_REPO:-<not found — set KAIRO_AI_REPO>}
  uv binary:      ${UV_BIN:-<not found — set UV_BIN>}
  config dir:     $CONFIG_DIR
  interval (sec): $INTERVAL
  logs:           $CONFIG_DIR/logs/profile-refresh.out.log
                  $CONFIG_DIR/logs/profile-refresh.err.log

Run without --dry-run to install (requires KAIRO_AI_REPO to point at a
checked-out kairo-ai repo, and uv on PATH or UV_BIN set).
EOF
    exit 0
fi

if [[ -z "$KAIRO_AI_REPO" || ! -d "$KAIRO_AI_REPO" ]]; then
    echo "kairo-ai repo not found. Set KAIRO_AI_REPO=/path/to/kairo-ai and retry." >&2
    exit 1
fi
if [[ ! -d "$KAIRO_AI_REPO/user_profile" ]]; then
    echo "KAIRO_AI_REPO ($KAIRO_AI_REPO) does not look like the kairo-ai repo (no user_profile/ dir)." >&2
    exit 1
fi
if [[ -z "$UV_BIN" || ! -x "$UV_BIN" ]]; then
    echo "uv not found. Set UV_BIN=/absolute/path/to/uv and retry." >&2
    exit 1
fi

mkdir -p "$HOME/Library/LaunchAgents" "$CONFIG_DIR" "$CONFIG_DIR/logs"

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
    <string>-m</string>
    <string>user_profile.refresh</string>
    <string>--config-dir</string>
    <string>$CONFIG_DIR</string>
  </array>
  <key>StartInterval</key>
  <integer>$INTERVAL</integer>
  <key>RunAtLoad</key>
  <true/>
  <key>StandardOutPath</key>
  <string>$CONFIG_DIR/logs/profile-refresh.out.log</string>
  <key>StandardErrorPath</key>
  <string>$CONFIG_DIR/logs/profile-refresh.err.log</string>
</dict>
</plist>
EOF

launchctl bootout "gui/$(id -u)" "$PLIST" 2>/dev/null || true
launchctl bootstrap "gui/$(id -u)" "$PLIST"
launchctl kickstart -k "gui/$(id -u)/$LABEL"

cat <<EOF
Installed $LABEL
  plist:       $PLIST
  kairo-ai:    $KAIRO_AI_REPO
  config dir:  $CONFIG_DIR
  interval:    every ${INTERVAL}s

Check:
  tail -f $CONFIG_DIR/logs/profile-refresh.out.log
  launchctl list | grep $LABEL
EOF
