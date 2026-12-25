#!/bin/bash
# Run as a regular user in a disposable Fedora session with Xvfb and AT-SPI.
set -eu
cd "$(dirname "$0")/.."
gcc packaging/fedora/test-field.c -o target/vt-field-test $(pkg-config --cflags --libs gtk+-3.0 atspi-2)
cd target
export DISPLAY=:88 XDG_RUNTIME_DIR=$(mktemp -d)
mkdir -p -m700 "$XDG_RUNTIME_DIR"
Xvfb :88 -screen 0 1280x800x24 -nolisten tcp >"$XDG_RUNTIME_DIR/xfield.log" 2>&1 &
pid=$!
trap 'kill $pid' EXIT
sleep 1
kill -0 "$pid"
dbus-run-session -- bash -ec '
NO_AT_BRIDGE=1 timeout 12 ./vt-field-test &
listener=$!
sleep 2
timeout 10 ./vt-field-test editor
wait "$listener"'
