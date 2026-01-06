# Bar Tally System

A comprehensive bar tally system (Strichliste) for managing beverages, users, payments, and accounting in a bar environment. Built in Rust for Orange Pi hardware with both local GUI access and web-based remote management.

## Architecture

The system is organized as a Rust workspace with three main crates:

- **`crates/core`** - Core business logic, data models, and services
- **`crates/gui`** - Slint-based GUI application for local access
- **`crates/api`** - Axum-based web API for remote access

## Features

- NFC-based user authentication with backup methods (password, email confirmation)
- Beverage inventory management with stock tracking
- Multiple payment methods (NFC, cash, PayPal, prepaid cards)
- Administrative functions with hierarchical permissions
- Interest and Pfand (deposit) system
- Transaction reversal capabilities
- Comprehensive audit logging
- Cross-platform deployment (development on macOS, production on Orange Pi)

## Development Setup

### Prerequisites

- Rust toolchain (install via [rustup](https://rustup.rs/))
- SQLite development libraries
- For Orange Pi cross-compilation: ARM64 GCC cross-compiler

### Building

```bash
# Build for development (native target)
cargo build

# Build for Orange Pi (ARM64 Linux)
cargo build --target aarch64-unknown-linux-gnu

# Run GUI application
cargo run --bin bar-tally-gui

# Run API server
cargo run --bin bar-tally-api
```

### Testing

```bash
# Run all tests
cargo test

# Run property-based tests
cargo test --features proptest
```

## Configuration

Copy `config.toml` and adjust settings for your environment. Key settings include:

- Database connection string
- NFC reader device path
- Email SMTP settings
- PayPal API credentials
- Session timeouts

## Deployment

The system is designed to run on Orange Pi hardware. Cross-compilation is configured in `.cargo/config.toml`.

## Project Status

This project is currently under development following a spec-driven development methodology. See `.kiro/specs/bar-tally-system/` for detailed requirements, design, and implementation tasks.

## License

MIT License - see LICENSE file for details.