#!/usr/bin/env bash
set -euo pipefail

rm -rf build
cmake -B build "$@"
cmake --build build -j4
