#!/usr/bin/env python3
"""Small local HTTP server for serving a kairo-ai artifact.

Run this with the kairo-ai environment so it can import ``decode`` and ``model``:

    cd ../kairo-ai
    uv run python ../kairo/tools/kairo_ai_server.py --artifact-dir artifacts/rnnt-trf-v1

The server intentionally binds to localhost by default. It is a development
bridge for the Rust backend, not a public API server.
"""

from __future__ import annotations

import argparse
import json
import sys
from http.server import BaseHTTPRequestHandler
from http.server import ThreadingHTTPServer
from pathlib import Path
from typing import Any


def _maybe_add_kairo_ai_repo(path: str | None) -> None:
    if path:
        sys.path.insert(0, str(Path(path).expanduser().resolve()))


class ConvertHandler(BaseHTTPRequestHandler):
    server: "KairoAiServer"

    def do_GET(self) -> None:
        if self.path == "/health":
            self._send_json({"ok": True, "model": str(self.server.artifact_dir)})
            return
        self.send_error(404)

    def do_POST(self) -> None:
        if self.path != "/convert":
            self.send_error(404)
            return

        try:
            length = int(self.headers.get("Content-Length", "0"))
            body = self.rfile.read(length).decode("utf-8")
            payload = json.loads(body) if body else {}
            text = str(payload["text"])
            left_context = str(payload.get("left_context", ""))
            beam_width = int(payload.get("beam_width", self.server.beam_width))
            expansion_width = int(
                payload.get("expansion_width", self.server.expansion_width)
            )
            max_symbols_per_step = int(
                payload.get("max_symbols_per_step", self.server.max_symbols_per_step)
            )
            max_output_length = int(
                payload.get("max_output_length", self.server.max_output_length)
            )
        except (KeyError, TypeError, ValueError, json.JSONDecodeError) as exc:
            self._send_json({"error": f"bad request: {exc}"}, status=400)
            return

        try:
            input_ids = self.server.input_vocab.encode(text)
            candidates = self.server.decode(
                self.server.model,
                input_ids,
                self.server.output_vocab,
                beam_width=beam_width,
                expansion_width=expansion_width,
                max_symbols_per_step=max_symbols_per_step,
                max_output_length=max_output_length,
            )
            self._send_json(
                {
                    "candidates": [
                        {
                            "text": candidate.text,
                            "score": float(candidate.confidence),
                            "log_score": float(candidate.score),
                        }
                        for candidate in candidates
                    ]
                }
            )
        except Exception as exc:  # pragma: no cover - defensive server boundary.
            self._send_json({"error": f"inference failed: {exc}"}, status=500)

    def log_message(self, fmt: str, *args: Any) -> None:
        if self.server.verbose:
            super().log_message(fmt, *args)

    def _send_json(self, payload: dict[str, Any], status: int = 200) -> None:
        data = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


class KairoAiServer(ThreadingHTTPServer):
    def __init__(
        self,
        server_address: tuple[str, int],
        handler_class: type[BaseHTTPRequestHandler],
        *,
        artifact_dir: Path,
        beam_width: int,
        expansion_width: int,
        max_symbols_per_step: int,
        max_output_length: int,
        verbose: bool,
    ) -> None:
        super().__init__(server_address, handler_class)
        from decode.beam import beam_search_decode
        from decode.greedy import load_model_from_artifact

        self.artifact_dir = artifact_dir
        self.beam_width = beam_width
        self.expansion_width = expansion_width
        self.max_symbols_per_step = max_symbols_per_step
        self.max_output_length = max_output_length
        self.verbose = verbose
        self.decode = beam_search_decode
        self.model, self.input_vocab, self.output_vocab = load_model_from_artifact(
            artifact_dir
        )


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--artifact-dir", type=Path, required=True)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--beam-width", type=int, default=5)
    parser.add_argument("--expansion-width", type=int, default=5)
    parser.add_argument("--max-symbols-per-step", type=int, default=4)
    parser.add_argument("--max-output-length", type=int, default=128)
    parser.add_argument(
        "--kairo-ai-repo",
        default=None,
        help="Optional path to kairo-ai when not running from that environment.",
    )
    parser.add_argument("--verbose", action="store_true")
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    _maybe_add_kairo_ai_repo(args.kairo_ai_repo)
    artifact_dir = args.artifact_dir.expanduser().resolve()
    server = KairoAiServer(
        (args.host, args.port),
        ConvertHandler,
        artifact_dir=artifact_dir,
        beam_width=args.beam_width,
        expansion_width=args.expansion_width,
        max_symbols_per_step=args.max_symbols_per_step,
        max_output_length=args.max_output_length,
        verbose=args.verbose,
    )
    print(f"kairo-ai server listening on http://{args.host}:{args.port}", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
