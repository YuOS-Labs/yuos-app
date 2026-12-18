"""ai-manager — the Agent's configured models, through `yu agent setup` like the AI pages."""

import json
import os
import subprocess

MODALITIES = ("text", "tts", "stt", "imagegen", "embed", "decision")


def _setup(*argv: str) -> dict:
    result = subprocess.run(
        [os.environ.get("YUOS_BIN", "/usr/local/bin/yu"), "agent", "setup", *argv],
        capture_output=True,
        text=True,
        check=False,
    )
    try:
        value = json.loads(result.stdout)
    except json.JSONDecodeError:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip() or "yu agent setup failed")
    if result.returncode != 0 or (isinstance(value, dict) and "error" in value):
        raise RuntimeError(value.get("error") if isinstance(value, dict) else str(value))
    return value if isinstance(value, dict) else {"result": value}


def _modality(modality: str) -> str:
    if modality not in MODALITIES:
        raise RuntimeError(f"unknown modality {modality}; use one of {', '.join(MODALITIES)}")
    return modality


def status(modality: str | None = None) -> dict:
    return _setup(_modality(modality), "--status") if modality else _setup("--status")


def providers(modality: str) -> dict:
    return _setup(_modality(modality), "--providers")


def models(provider: str) -> dict:
    return _setup("text", "models", "--provider", provider)


def set_model(modality: str, provider: str, model: str) -> dict:
    return _setup(_modality(modality), "apply", "--provider", provider, "--model", model)
