#!/usr/bin/env bash
# Fetch the model yt-transcribe runs on into a model directory.
#
# It is the pt-BR fine-tune (TAGARELA) of NVIDIA Parakeet TDT 0.6B v3, in ONNX fp32 (~2.5 GB).
# The stock weights take no language hint and mix English into spontaneous Brazilian Portuguese
# (measured, see README "Known limits"); fp32 is the layout this fine-tune was exported in.
# Not shipped in the program .deb: it is large and separately licensed (CC-BY-4.0).
#
# Usage: bash scripts/fetch-model.sh [target-dir]   (default models/tdt)
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

DIR="${1:-models/tdt}"
BASE="https://huggingface.co/alefiury/parakeet-tdt-0.6b-v3-ptBR-TAGARELA-onnx/resolve/main"
mkdir -p "$DIR"

for f in encoder-model.onnx encoder-model.onnx.data decoder_joint-model.onnx nemo128.onnx vocab.txt; do
    if [ -s "$DIR/$f" ]; then
        echo "have $f"
        continue
    fi
    echo "fetching $f"
    curl -sL --fail --retry 3 -o "$DIR/$f" "$BASE/$f"
done

ls -la "$DIR"
