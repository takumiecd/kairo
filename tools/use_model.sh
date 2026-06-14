#!/usr/bin/env bash
# Switch the local kairo-ai inference server to a different model artifact.
#
# Usage:
#   ./tools/use_model.sh                 # show the active model and list available ones
#   ./tools/use_model.sh rnnt-trf-v2     # switch to artifacts/rnnt-trf-v2
#   ./tools/use_model.sh v2              # shorthand for rnnt-trf-v<N>
#   ./tools/use_model.sh /abs/path/dir   # switch to an explicit artifact dir
#
# This is a thin front-end over install_kairo_ai_launch_agent.sh: it resolves the
# artifact dir, then re-runs the installer (which regenerates the launchd plist
# and restarts the agent). Override KAIRO_AI_REPO / HOST / PORT just like there.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
KAIRO_AI_REPO="${KAIRO_AI_REPO:-$(cd "$REPO_ROOT/../kairo-ai" && pwd)}"
ARTIFACTS_DIR="$KAIRO_AI_REPO/artifacts"
LABEL="dev.kairo.ai-server"
PLIST="$HOME/Library/LaunchAgents/$LABEL.plist"

active_model() {
    if [[ -f "$PLIST" ]]; then
        # the line after <string>--artifact-dir</string> holds the path
        grep -A1 -- '--artifact-dir' "$PLIST" 2>/dev/null \
            | tail -1 | sed -E 's@.*<string>(.*)</string>.*@\1@'
    fi
}

list_models() {
    local current
    current="$(active_model)"
    echo "Available models in $ARTIFACTS_DIR:"
    for dir in "$ARTIFACTS_DIR"/*/; do
        [[ -d "$dir" ]] || continue
        local name marker=""
        name="$(basename "$dir")"
        [[ -f "${dir%/}/config.json" ]] || marker=" (no config.json)"
        if [[ "${dir%/}" == "$current" ]]; then
            echo "  * $name$marker   <- active"
        else
            echo "    $name$marker"
        fi
    done
}

if [[ $# -eq 0 ]]; then
    current="$(active_model)"
    echo "Active model: ${current:-<none / agent not installed>}"
    echo
    list_models
    echo
    echo "Switch with: ./tools/use_model.sh <name>"
    exit 0
fi

REQUEST="$1"

# Resolve the artifact dir.
if [[ "$REQUEST" == /* || "$REQUEST" == */* ]]; then
    ARTIFACT_DIR="$REQUEST"
elif [[ -d "$ARTIFACTS_DIR/$REQUEST" ]]; then
    ARTIFACT_DIR="$ARTIFACTS_DIR/$REQUEST"
elif [[ "$REQUEST" =~ ^v[0-9]+$ && -d "$ARTIFACTS_DIR/rnnt-trf-$REQUEST" ]]; then
    # shorthand: "v2" -> "rnnt-trf-v2"
    ARTIFACT_DIR="$ARTIFACTS_DIR/rnnt-trf-$REQUEST"
else
    echo "Model not found: $REQUEST" >&2
    echo >&2
    list_models >&2
    exit 1
fi

if [[ ! -d "$ARTIFACT_DIR" ]]; then
    echo "artifact dir not found: $ARTIFACT_DIR" >&2
    exit 1
fi

echo "Switching kairo-ai server to: $ARTIFACT_DIR"
ARTIFACT_DIR="$ARTIFACT_DIR" exec "$REPO_ROOT/tools/install_kairo_ai_launch_agent.sh"
