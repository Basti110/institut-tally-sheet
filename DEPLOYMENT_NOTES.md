# Orange Pi Deployment Notes

## Development Environment
- Host: ARM64 macOS (aarch64-apple-darwin)
- Target: Orange Pi ARM64 Linux (aarch64-unknown-linux-gnu)

## Deployment Strategy

Since we're developing on ARM64 macOS, we have several options for Orange Pi deployment:

### Option 1: Direct Compilation on Orange Pi (Recommended for development)
- Copy source code to Orange Pi
- Install Rust on Orange Pi: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- Compile natively on the device: `cargo build --release`

### Option 2: Docker Cross-Compilation (For CI/CD)
- Use a Linux ARM64 Docker container
- Build inside container with proper Linux libraries
- Copy binary to Orange Pi

### Option 3: Proper Cross-Compilation Setup (Future)
- Install aarch64-linux-gnu-gcc (requires Linux cross-compiler)
- Set up proper sysroot with Linux libraries
- Configure Cargo for cross-compilation

## Current Setup
- Native ARM64 development on macOS
- All dependencies installed for local development
- Cross-compilation target (aarch64-unknown-linux-gnu) available
- Ready for native development and testing

## Next Steps
1. Develop and test locally on macOS
2. When ready for Orange Pi deployment, choose deployment strategy
3. Set up Orange Pi with required system dependencies (SQLite, NFC libraries)