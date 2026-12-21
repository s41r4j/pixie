#!/usr/bin/env bash
# Build a relocatable Apple Silicon runtime for the optional Caramel-2 release asset.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
output="$1"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
export UV_PYTHON_INSTALL_DIR="$scratch/managed"
export MACOSX_DEPLOYMENT_TARGET=14.0
version=3.12.16

uv python install "$version" --no-bin
python="$(uv python find --managed-python "$version")"
mkdir "$scratch/package"
cp -R "$(dirname "$(dirname "$python")")" "$scratch/package/runtime"
runtime="$scratch/package/runtime"
uv pip sync --python "$runtime/bin/python3.12" \
    --target "$runtime/lib/python3.12/site-packages" \
    --python-platform aarch64-apple-darwin --only-binary :all: --require-hashes \
    "$repo/resources/caramel/requirements.lock"

mkdir "$runtime/caramel-licenses"
cp "$repo/resources/caramel/"{LICENSE,NOTICE} "$runtime/caramel-licenses/"
# What the wheels and the Python build contain without saying so in a licence file of their own.
cp "$repo/resources/caramel/licenses/"*.txt "$runtime/caramel-licenses/"
cp "$runtime/lib/python3.12/site-packages/_soundfile_data/COPYING" "$runtime/caramel-licenses/libsndfile-LGPL-2.1.txt"
cp "$runtime/lib/python3.12/LICENSE.txt" "$runtime/caramel-licenses/python-LICENSE.txt"
# Validate Python's relocation and the pure Python imports before creating the asset.
mv "$scratch/package" "$scratch/relocated"
"$scratch/relocated/runtime/bin/python3.12" -s -B -c 'import numpy, scipy, soundfile, tokenizers'
mkdir -p "$(dirname "$output")"
tar -czf "$output" -C "$scratch/relocated" runtime
