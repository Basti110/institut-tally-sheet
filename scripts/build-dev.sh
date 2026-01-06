#!/bin/bash
# Development build script

set -e

echo "Building Bar Tally System for development..."

# Build all targets
cargo build

echo "Development build completed successfully!"
echo "Binaries are located in target/debug/"
echo ""
echo "Available binaries:"
echo "- bar-tally-system (main entry point)"
echo "- bar-tally-gui (GUI application)"  
echo "- bar-tally-api (API server)"
echo ""
echo "Run with:"
echo "  cargo run --bin bar-tally-system"
echo "  cargo run --bin bar-tally-gui"
echo "  cargo run --bin bar-tally-api"