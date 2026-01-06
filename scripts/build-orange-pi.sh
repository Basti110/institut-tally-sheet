#!/bin/bash
# Build script for Orange Pi ARM64 deployment

set -e

echo "Building Bar Tally System for Orange Pi (ARM64 Linux)..."

# Build for Orange Pi target
cargo build --target aarch64-unknown-linux-gnu --release

echo "Build completed successfully!"
echo "Binaries are located in target/aarch64-unknown-linux-gnu/release/"
echo ""
echo "Available binaries:"
echo "- bar-tally-system (main entry point)"
echo "- bar-tally-gui (GUI application)"
echo "- bar-tally-api (API server)"
echo ""
echo "Note: Cross-compilation requires ARM64 GCC toolchain to be installed."
echo "On macOS: brew install aarch64-elf-gcc"
echo "On Ubuntu: sudo apt-get install gcc-aarch64-linux-gnu"