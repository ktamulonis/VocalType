#!/bin/sh
set -eu
mkdir -p target
c++ -std=c++17 scripts/link.cpp -I/opt/homebrew/opt/ggml/include \
 -I/opt/homebrew/opt/whisper.cpp/include -L/opt/homebrew/opt/whisper.cpp/lib \
 -I/opt/homebrew/opt/llama.cpp/include -L/opt/homebrew/opt/llama.cpp/lib \
 -lwhisper -lllama -o target/link
target/link "$1"
