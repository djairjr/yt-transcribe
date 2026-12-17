#!/usr/bin/env bash
# Build the yt-transcribe-model .deb: the pt-BR fine-tune of Parakeet TDT 0.6B v3 (ONNX fp32).
#
# Kept apart from the program package on purpose -- the weights are ~2.5 GB and
# separately licensed (CC-BY-4.0), so a user who only wants the binary should
# not have to pull them.
#
# Installs into /usr/share/yt-transcribe/models/tdt, which is where the binary
# looks by default (after --model and $YT_TRANSCRIBE_MODEL).
#
# Usage: bash packaging/build-deb-model.sh
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

SRC=models/tdt
# The version of the WEIGHTS, not of the program: 0.3.0 is the pt-BR fine-tune (0.2.x were the stock
# int8 weights).
VERSION=0.3.0
# The ONNX weights are architecture-independent.
ARCH=all
PKG="yt-transcribe-model_${VERSION}_${ARCH}"
DEST=usr/share/yt-transcribe/models/tdt

[ -d "$SRC" ] || { echo "error: $SRC missing -- run: bash scripts/fetch-model.sh" >&2; exit 1; }

STAGE=$(mktemp -d "${TMPDIR:-/tmp}/yt-transcribe-model-deb.XXXXXX")
trap 'rm -rf "$STAGE"' EXIT

install -d "$STAGE/$DEST"
for f in encoder-model.onnx encoder-model.onnx.data decoder_joint-model.onnx nemo128.onnx vocab.txt; do
    [ -s "$SRC/$f" ] || { echo "error: $SRC/$f missing -- run: bash scripts/fetch-model.sh" >&2; exit 1; }
    install -Dm644 "$SRC/$f" "$STAGE/$DEST/$f"
done

install -d "$STAGE/usr/share/doc/yt-transcribe-model"
cat > "$STAGE/usr/share/doc/yt-transcribe-model/README" <<'EOF'
Parakeet TDT 0.6B v3, pt-BR fine-tune (ONNX, fp32) for yt-transcribe.

Source: https://huggingface.co/alefiury/parakeet-tdt-0.6b-v3-ptBR-TAGARELA-onnx
Base model: nvidia/parakeet-tdt-0.6b-v3
License: CC-BY-4.0 (the model weights; not the yt-transcribe code)

Installed to /usr/share/yt-transcribe/models/tdt/
EOF

mkdir -p "$STAGE/DEBIAN"
SIZE=$(du -sk "$STAGE/usr" | cut -f1)
cat > "$STAGE/DEBIAN/control" <<EOF
Package: yt-transcribe-model
Version: ${VERSION}
Section: sound
Priority: optional
Architecture: ${ARCH}
Installed-Size: ${SIZE}
Maintainer: Djair Guilherme da Silva Junior <djair.jr@gmail.com>
Recommends: yt-transcribe
Description: Parakeet TDT 0.6B v3 pt-BR ONNX weights for yt-transcribe
 The pt-BR fine-tune of NVIDIA Parakeet TDT 0.6B v3 speech model in ONNX (fp32) form, installed
 to /usr/share/yt-transcribe/models/tdt/ where yt-transcribe looks for it.
 .
 Brazilian Portuguese: no language mixing on spontaneous speech, unlike the stock weights.
 Weights are CC-BY-4.0; see /usr/share/doc/yt-transcribe-model/README.
EOF

# xz, not zstd: dpkg before 1.21.18 (Ubuntu 22.04 ships 1.21.1) cannot read a zstd .deb. fp32
# weights barely compress, so a light level costs little size and keeps the build to minutes.
dpkg-deb --root-owner-group -Zxz -z3 --build "$STAGE" "$PKG.deb"
echo "== built =="
ls -la "$PKG.deb"
dpkg-deb --info "$PKG.deb" | head -14
