# Implementation Plan: Bar Tally System

## Overview

This implementation plan converts the bar tally system design into discrete coding tasks for a Rust-based application running on Orange Pi. The system uses Slint for the GUI, Axum for web services, SQLite for data persistence, and integrates with NFC readers and PayPal for payments.

## Tasks

- [x] 1. Install and set up development environment
  - [x] 1.1 Install Rust toolchain
    - Install Rust using rustup: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
    - Add ARM64 target for Orange Pi: `rustup target add aarch64-unknown-linux-gnu`
    - Install cross-compilation tools and linker
    - _Requirements: Development environment setup_

  - [x] 1.2 Install system dependencies
    - Install SQLite development libraries: `brew install sqlite3`
    - Install NFC libraries: `brew install libnfc` (for development, will need different setup on Orange Pi)
    - Install cross-compilation toolchain for ARM64
    - _Requirements: System dependencies_

  - [x] 1.3 Set up Orange Pi cross-compilation environment
    - Install ARM64 GCC cross-compiler
    - Configure Cargo for cross-compilation
    - Set up target-specific environment variables
    - _Requirements: Orange Pi deployment_

- [x] 2. Set up project structure and dependencies
  - Create Rust project with Cargo.toml
  - Add dependencies: slint, axum, sqlx, tokio, serde, uuid, chrono, rust_decimal
  - Set up workspace structure with separate modules for GUI, API, and core logic
  - Configure cross-compilation settings in .cargo/config.toml
  - _Requirements: All system requirements_

- [x] 3. Implement database schema and migrations
  - [x] 3.1 Create SQLite database schema
    - Design tables for users, beverages, transactions, stock_logs, price_history
    - Create indexes for performance optimization
    - Set up foreign key constraints and data integrity rules
    - _Requirements: 13.1, 13.2, 13.4_

  - [x] 3.2 Write property test for database schema integrity
    - **Property 17: Data Integrity Preservation**
    - **Validates: Requirements 13.1, 13.2, 13.4**

  - [x] 3.3 Implement database migration system
    - Create migration runner for schema updates
    - Implement rollback capabilities for development
    - _Requirements: 13.2, 13.4_

- [x] 4. Implement core data models and validation
  - [x] 4.1 Create core data model structs
    - Implement User, Beverage, Transaction, StockLog, BeverageCostHistory models
    - Add serde serialization/deserialization
    - Implement validation logic for all models
    - _Requirements: 1.2, 1.4, 1.5, 6.10, 6.11_

  - [x] 4.2 Write property test for user creation completeness
    - **Property 1: User Creation Completeness**
    - **Validates: Requirements 1.2, 1.4, 1.5**

  - [x] 4.3 Write property test for input validation
    - **Property 19: Input Validation Completeness**
    - **Validates: Requirements 1.6, 3.5**

- [x] 5. Implement authentication service
  - [x] 5.1 Create NFC reader integration
    - Implement NFC reader wrapper using libnfc bindings
    - Handle NFC card detection and UID extraction
    - Implement error handling for hardware failures
    - _Requirements: 2.1, 2.2_

  - [x] 5.2 Implement authentication service
    - Create AuthService with NFC, password, and email confirmation methods
    - Implement session management with timeouts
    - Create email confirmation token system
    - _Requirements: 2.1, 2.3, 2.6, 2.7, 2.8, 9.5_

  - [x] 5.3 Write property test for NFC authentication consistency
    - **Property 2: NFC Authentication Consistency**
    - **Validates: Requirements 2.1, 2.3, 2.5**

  - [x] 5.4 Write property test for email confirmation session management
    - **Property 21: Email Confirmation Session Management**
    - **Validates: Requirements 2.6, 2.7, 2.8, 9.7, 9.8, 9.9**

  - [x] 5.5 Write property test for session management consistency
    - **Property 12: Session Management Consistency**
    - **Validates: Requirements 9.5**

- [x] 6. Checkpoint - Core authentication and data models
  - Ensure all tests pass, ask the user if questions arise.

- [x] 7. Implement user management service
  - [x] 7.1 Create UserManager service
    - Implement user CRUD operations
    - Add tick balance management functions
    - Implement admin privilege elevation system
    - _Requirements: 1.1, 1.3, 11.1, 11.2, 11.3_

  - [x] 7.2 Write property test for master admin uniqueness
    - **Property 13: Master Admin Uniqueness**
    - **Validates: Requirements 11.1, 11.2, 11.3**

  - [x] 7.3 Write unit tests for user management edge cases
    - Test duplicate user creation prevention
    - Test invalid email format handling
    - _Requirements: 1.1, 1.6_

- [x] 8. Implement stock management service
  - [x] 8.1 Create StockManager service
    - Implement beverage type management
    - Add stock level tracking with audit logging
    - Implement case price calculation and bottle cost tracking
    - _Requirements: 3.1, 3.2, 3.3, 3.8, 3.9, 3.10, 6.6, 6.7, 6.8_

  - [x] 8.2 Write property test for stock operation integrity
    - **Property 3: Stock Operation Integrity**
    - **Validates: Requirements 3.1, 3.2, 3.3, 3.6, 3.7, 3.8, 3.9, 3.10**

  - [x] 8.3 Write property test for admin access control
    - **Property 4: Admin Access Control**
    - **Validates: Requirements 3.4, 9.4, 11.4**

  - [x] 8.4 Write property test for case price calculation accuracy
    - **Property 22: Case Price Calculation Accuracy**
    - **Validates: Requirements 6.6, 6.7, 6.8**

- [x] 9. Implement transaction processing service
  - [x] 9.1 Create TransactionProcessor service
    - Implement beverage purchase logic with stock deduction
    - Add transaction reversal functionality with time limits
    - Implement price history tracking for all transactions
    - _Requirements: 4.2, 4.3, 4.4, 4.5, 8.1, 8.2, 8.4, 6.11, 6.12_

  - [x] 9.2 Write property test for transaction processing consistency
    - **Property 5: Transaction Processing Consistency**
    - **Validates: Requirements 4.2, 4.3, 4.4, 4.5**

  - [x] 9.3 Write property test for transaction reversal correctness
    - **Property 10: Transaction Reversal Correctness**
    - **Validates: Requirements 8.1, 8.2, 8.3, 8.4**

  - [x] 9.4 Write property test for historical price accuracy
    - **Property 24: Historical Price Accuracy**
    - **Validates: Requirements 6.10, 6.11, 6.12**

- [x] 10. Implement payment processing service
  - [x] 10.1 Create PaymentProcessor service
    - Implement PayPal API integration
    - Add cash payment processing with admin verification
    - Implement prepaid card system with bonus calculations
    - _Requirements: 5.1, 5.2, 5.3, 5.6, 5.7, 5.8_

  - [x] 10.2 Write property test for payment processing correctness
    - **Property 6: Payment Processing Correctness**
    - **Validates: Requirements 5.2, 5.3, 5.4, 5.6, 5.7, 5.8**

  - [x] 10.3 Write property test for prepaid card bonus calculation
    - **Property 23: Prepaid Card Bonus Calculation**
    - **Validates: Requirements 5.6, 5.7, 5.8, 5.9**

- [x] 11. Implement interest and Pfand system
  - [x] 11.1 Create interest calculation service
    - Implement configurable interest rates for positive/negative balances
    - Add scheduled interest application with time-based calculations
    - Implement Pfand deposit and redemption tracking
    - _Requirements: 7.1, 7.2, 7.3, 7.4, 7.5_

  - [x] 11.2 Write property test for interest calculation accuracy
    - **Property 8: Interest Calculation Accuracy**
    - **Validates: Requirements 7.1, 7.2, 7.5**

  - [x] 11.3 Write property test for Pfand system correctness
    - **Property 9: Pfand System Correctness**
    - **Validates: Requirements 7.3, 7.4**

- [x] 12. Checkpoint - Core business logic complete
  - Ensure all tests pass, ask the user if questions arise.

- [-] 13. Implement Slint GUI application
  - [x] 13.1 Create main GUI application structure
    - Set up Slint application with main window
    - Implement login screen with NFC, password, and email options
    - Create main beverage selection interface
    - _Requirements: 9.1, 9.2, 9.3, 9.7, 9.8_

  - [x] 13.2 Implement modern UI design system
    - Create Slint theme with modern color palette (navy #1a365d, amber #d69e2e)
    - Implement consistent typography system with Inter font family
    - Set up 8px grid system for consistent spacing and layout
    - Create reusable UI components (buttons, cards, input fields)
    - _Requirements: 14.1, 14.2, 14.7, 14.8, 14.11_

  - [x] 13.3 Create modern component library
    - Implement primary and secondary button styles with hover effects
    - Create card components with subtle shadows and hover elevation
    - Design input fields with focus states and validation styling
    - Add icon system with consistent outline-style icons
    - _Requirements: 14.3, 14.9, 14.10_

  - [ ] 13.4 Implement responsive design and animations
    - Create responsive grid layout that adapts to different screen sizes
    - Implement smooth transitions and micro-interactions (200-300ms duration)
    - Add loading states with elegant spinners and skeleton screens
    - Ensure minimum 44px touch targets for mobile interaction
    - _Requirements: 14.2, 14.4_

  - [x] 13.5 Implement accessibility and visual feedback
    - Ensure WCAG AA compliance for color contrast ratios
    - Add clear focus indicators for keyboard navigation
    - Implement proper ARIA labels and semantic structure
    - Create visual feedback for all user actions and state changes
    - _Requirements: 14.6, 14.9, 14.12_

  - [x] 13.6 Write property test for modern UI design consistency
    - **Property 25: Modern UI Design Consistency**
    - **Validates: Requirements 14.1, 14.2, 14.3, 14.4, 14.5, 14.6, 14.7, 14.8, 14.9, 14.10, 14.11, 14.12**

  - [x] 13.7 Implement beverage selection and purchase flow
    - Create modern beverage grid with card-based layout and hover effects
    - Implement purchase confirmation with smooth animations
    - Add real-time stock level updates with visual feedback
    - Apply consistent modern styling to all interactive elements
    - _Requirements: 4.1, 4.2, 4.5, 9.1, 14.8, 14.9_

  - [x] 13.8 Create modern admin interface screens
    - Implement stock management screen with modern card-based layout
    - Create user management interface with consistent styling
    - Add cash tracking screens with professional visual design
    - Apply modern color scheme and typography throughout admin interface
    - _Requirements: 11.4, 11.6, 11.7, 11.8, 12.1, 12.2, 12.3, 14.5, 14.12_

  - [x] 13.9 Write integration tests for GUI workflows
    - Test complete purchase flow from login to transaction
    - Test admin stock management workflow
    - Verify modern UI elements render correctly across different screen sizes
    - _Requirements: 9.1, 9.2, 11.4, 14.2_

- [x] 14. Implement web API endpoints and modern web interface
  - [x] 14.1 Create Axum web server with authentication endpoints
    - Implement REST API for authentication (NFC, password, email)
    - Add session management and JWT token handling
    - Create user profile and balance endpoints
    - _Requirements: 10.1, 10.3, 10.4_

  - [x] 14.2 Implement modern web interface styling
    - Create CSS framework with modern design system matching GUI
    - Implement responsive web design with mobile-first approach
    - Use CSS custom properties for consistent theming
    - Ensure visual consistency between GUI and web interfaces
    - _Requirements: 14.1, 14.2, 14.5, 14.12_

  - [x] 14.3 Implement beverage and transaction endpoints
    - Create endpoints for beverage listing and purchasing
    - Add transaction history and reversal endpoints
    - Implement payment processing endpoints
    - Apply modern UI styling to all web interface elements
    - _Requirements: 10.2, 10.3, 14.8, 14.9_

  - [x] 14.4 Create admin API endpoints with modern interface
    - Implement stock management API endpoints
    - Add user administration endpoints with modern styling
    - Create reporting and analytics endpoints
    - Ensure professional appearance for financial transaction interfaces
    - _Requirements: 11.9, 11.10, 14.12_

  - [x] 14.5 Write property test for web interface functionality parity
    - **Property 20: Web Interface Functionality Parity**
    - **Validates: Requirements 10.3**

- [x] 15. Implement cash tracking and reporting
  - [x] 15.1 Create cash management service
    - Implement cash balance tracking with admin documentation
    - Add cash reconciliation reporting
    - Create audit logging for all cash movements
    - _Requirements: 12.1, 12.2, 12.3_

  - [x] 15.2 Write property test for cash balance accuracy
    - **Property 16: Cash Balance Accuracy**
    - **Validates: Requirements 12.1, 12.2, 12.3**

- [x] 16. Implement admin functionality and logging
  - [x] 16.1 Create admin services
    - Implement comprehensive admin action logging
    - Add system configuration management
    - Create data export functionality
    - _Requirements: 11.5, 11.10, 13.5_

  - [x] 16.2 Write property test for admin action logging ✅ PBT PASSED
    - **Property 14: Admin Action Logging**
    - **Validates: Requirements 11.5**

  - [x] 16.3 Write property test for admin functionality access ✅ PBT PASSED
    - **Property 15: Admin Functionality Access**
    - **Validates: Requirements 11.6, 11.7, 11.8, 11.10**

  - [x] 16.4 Write property test for data export consistency ✅ PBT PASSED
    - **Property 18: Data Export Consistency**
    - **Validates: Requirements 13.5**

- [x] 17. Implement pricing and profit calculation
  - [x] 17.1 Create pricing management service
    - Implement dynamic pricing with historical tracking
    - Add profit margin calculations using cost history
    - Create pricing configuration interface for admins
    - _Requirements: 6.1, 6.2, 6.3, 6.4, 6.5, 6.9_

  - [x] 17.2 Write property test for pricing configuration consistency
    - **Property 7: Pricing Configuration Consistency**
    - **Validates: Requirements 6.1, 6.2, 6.3, 6.6, 6.7, 6.8, 6.9, 6.10, 6.11, 6.12**

- [x] 18. Integration and system testing
  - [x] 18.1 Wire all components together
    - Connect GUI to business services
    - Integrate web API with core services
    - Set up proper error handling and logging throughout
    - _Requirements: All requirements_

  - [x] 18.2 Write integration tests for complete workflows
    - Test end-to-end user registration and purchase flow
    - Test admin stock management and pricing workflows
    - Test payment processing and cash reconciliation
    - _Requirements: All requirements_

- [ ] 19. Deployment and configuration
  - [ ] 19.1 Create Orange Pi deployment configuration
    - Set up cross-compilation for ARM64 target
    - Create systemd service files for auto-start
    - Configure NFC reader hardware integration
    - _Requirements: System deployment_

  - [ ] 19.2 Create installation and setup scripts
    - Write database initialization scripts
    - Create master admin setup process
    - Add configuration file templates
    - _Requirements: 11.1, System setup_

- [ ] 20. Final checkpoint - Complete system validation
  - Ensure all tests pass, ask the user if questions arise.

## Notes

- All tasks are required for comprehensive system validation
- Each task references specific requirements for traceability
- Checkpoints ensure incremental validation
- Property tests validate universal correctness properties using `proptest` crate
- Unit tests validate specific examples and edge cases
- The system uses Rust with Slint for GUI, Axum for web API, and SQLite for persistence
- Cross-compilation setup is required for Orange Pi ARM64 deployment