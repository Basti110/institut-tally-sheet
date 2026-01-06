# Requirements Document

## Introduction

A comprehensive bar tally system (Strichliste) for managing beverages, users, payments, and accounting in a bar environment. The system runs on Orange Pi hardware using Rust and provides both local GUI access and online account management.

## Glossary

- **System**: The bar tally system software
- **Tally_Manager**: Core component managing beverage tallies and transactions
- **User_Manager**: Component handling user accounts and authentication
- **Payment_Processor**: Component processing payments via various methods
- **Stock_Manager**: Component managing beverage inventory
- **Admin_Interface**: Administrative interface for system management
- **Master_Admin**: Primary administrator with full system control and user elevation privileges
- **Admin_User**: Elevated user with administrative privileges granted by Master_Admin
- **NFC_Reader**: Near Field Communication device for user identification
- **Tick**: Unit of currency used in the bar system
- **Beverage**: Any drink item tracked by the system
- **Pfand**: Deposit system for returnable containers

## Requirements

### Requirement 1: User Management

**User Story:** Als Barbesitzer möchte ich Benutzer einfach verwalten können, damit ich den Überblick über alle Kunden behalte.

#### Acceptance Criteria

1. THE User_Manager SHALL create new user accounts with minimal input
2. WHEN a user is created, THE System SHALL assign a unique user identifier (UID)
3. THE User_Manager SHALL support multiple NFC identifiers per user account
4. THE System SHALL store user name, email address, password, and fantasy display name
5. THE System SHALL track owned and owed ticks for each user
6. WHEN user data is modified, THE System SHALL validate all required fields

### Requirement 2: NFC Authentication and Backup Methods

**User Story:** Als Benutzer möchte ich mich per NFC identifizieren können, und wenn ich meinen Tag vergessen habe, über E-Mail-Bestätigung auf mein Konto zugreifen können.

#### Acceptance Criteria

1. WHEN an NFC tag is presented, THE NFC_Reader SHALL identify the associated user
2. THE System SHALL support both NFC tags and NFC-enabled phones for identification
3. WHEN NFC authentication succeeds, THE System SHALL grant access to user functions
4. IF NFC authentication fails, THEN THE System SHALL provide alternative login methods
5. THE System SHALL allow multiple NFC identifiers per user account
6. WHEN a user enters their name without NFC tag, THE System SHALL send email confirmation
7. WHEN email confirmation is completed, THE System SHALL allow beverage purchases to be charged to that user account
8. THE System SHALL maintain session state during email confirmation process

### Requirement 3: Beverage Stock Management

**User Story:** Als Administrator möchte ich Getränkebestände verwalten können, damit ich immer weiß, was verfügbar ist.

#### Acceptance Criteria

1. THE Stock_Manager SHALL maintain current stock levels for each beverage type
2. THE System SHALL allow Admin_Users to add and remove beverages from stock
3. WHEN Admin_Users modify stock quantities, THE System SHALL update stock levels immediately
4. THE System SHALL require admin user authentication for all stock modifications
5. WHEN stock is modified, THE System SHALL require an explanation from predefined options
6. THE System SHALL create an unchangeable log entry for all stock modifications
7. THE System SHALL record date, time, amount changed, and before/after quantities
8. WHEN adding stock, THE System SHALL allow entry of case price and bottle count per case
9. THE System SHALL calculate and store individual bottle cost from case price
10. THE System SHALL apply calculated bottle cost to profit margin calculations

### Requirement 4: Beverage Transaction Processing

**User Story:** Als Benutzer möchte ich Getränke einfach auswählen und kaufen können, damit der Kaufvorgang schnell abläuft.

#### Acceptance Criteria

1. THE System SHALL display available beverage types with current stock
2. WHEN a beverage is selected, THE System SHALL deduct the appropriate tick cost
3. THE System SHALL support fractional tick costs (0.5, 1, 2, 2.5 ticks)
4. WHEN insufficient ticks are available, THE System SHALL allow negative balance
5. THE System SHALL update user's tick balance immediately after transaction

### Requirement 5: Payment Processing

**User Story:** Als Benutzer möchte ich verschiedene Zahlungsmethoden nutzen können, damit ich flexibel bezahlen kann.

#### Acceptance Criteria

1. THE Payment_Processor SHALL accept PayPal payments for tick purchases
2. THE Payment_Processor SHALL accept cash payments for tick purchases
3. WHEN payment is processed, THE System SHALL update user's tick balance
4. THE System SHALL maintain a record of all payment transactions
5. THE System SHALL support quantity discounts for bulk tick purchases
6. THE System SHALL offer prepaid tick cards with bonus ticks
7. WHEN a user purchases a 10-tick card, THE System SHALL credit 11 ticks to their account
8. THE System SHALL track prepaid card sales separately from regular tick purchases
9. THE System SHALL allow configuration of different prepaid card denominations and bonuses

### Requirement 6: Accounting and Cost Management

**User Story:** Als Administrator möchte ich Kosten und Preise verwalten können, damit die Bar profitabel bleibt.

#### Acceptance Criteria

1. THE System SHALL maintain configurable cost per tick in real currency
2. WHEN tick cost is changed by Admin_Users, THE System SHALL apply new pricing to future transactions
3. THE System SHALL maintain historical pricing for existing owed balances
4. THE System SHALL allow Admin_Users to track beverage delivery costs and expenses
5. THE System SHALL calculate and display profit margins per beverage
6. WHEN Admin_Users add stock, THE System SHALL allow entry of case price (Kastenpreis)
7. THE System SHALL automatically calculate bottle price from case price and bottle count
8. THE System SHALL apply calculated bottle price to all bottles added until price is changed
9. THE System SHALL maintain price history for cost tracking and profit calculation
10. WHEN beverage selling prices are changed, THE System SHALL create price history entry
11. THE System SHALL store the exact price paid for each beverage at transaction time
12. THE System SHALL allow querying historical prices for any beverage at any point in time

### Requirement 7: Interest and Pfand System

**User Story:** Als Barbesitzer möchte ich Zinsen und Pfand verwalten können, damit das Kreditsystem fair funktioniert.

#### Acceptance Criteria

1. WHEN a user has negative tick balance, THE System SHALL apply interest charges
2. WHEN a user has positive tick balance, THE System SHALL apply bonus interest
3. THE System SHALL track Pfand deposits for returnable containers
4. THE System SHALL allow Pfand redemption and balance adjustment
5. THE System SHALL calculate interest based on configurable rates and time periods

### Requirement 8: Transaction Reversal

**User Story:** Als Benutzer möchte ich versehentliche Buchungen rückgängig machen können, damit Fehler korrigiert werden können.

#### Acceptance Criteria

1. THE System SHALL allow users to revert their own recent transactions
2. WHEN a transaction is reverted, THE System SHALL restore previous balances
3. THE System SHALL maintain audit trail of all reversals
4. THE System SHALL limit reversal timeframe to prevent abuse
5. THE System SHALL require confirmation before processing reversals

### Requirement 9: GUI Interface

**User Story:** Als Benutzer möchte ich eine einfache Benutzeroberfläche haben, damit ich das System intuitiv bedienen kann.

#### Acceptance Criteria

1. THE System SHALL display beverage selection with clear pricing
2. THE System SHALL provide payment buttons for NFC, cash, and PayPal
3. THE System SHALL support login via name/password or name/email confirmation
4. THE System SHALL provide access to admin area with proper authentication
5. THE System SHALL automatically log out users after inactivity timeout
6. THE System SHALL display current and historical tick balances
7. WHEN a user enters only their name, THE System SHALL initiate email confirmation process
8. WHEN email confirmation is pending, THE System SHALL display confirmation status
9. THE System SHALL allow beverage purchases during active email confirmation session

### Requirement 10: Online Access

**User Story:** Als Benutzer möchte ich online auf mein Konto zugreifen können, damit ich auch von zu Hause aus bezahlen kann.

#### Acceptance Criteria

1. THE System SHALL provide web interface accessible via VPN
2. THE System SHALL allow PayPal payments through web interface
3. THE System SHALL allow users to modify their account data online
4. THE System SHALL display personal tick history and current balance
5. THE System SHALL show ranking lists and party advertisements

### Requirement 11: Administrative Functions and User Management

**User Story:** Als Master-Administrator möchte ich andere Benutzer zu Administratoren ernennen können, damit ich Verwaltungsaufgaben delegieren kann.

#### Acceptance Criteria

1. THE System SHALL designate one Master_Admin with full system control
2. THE Master_Admin SHALL elevate normal users to Admin_User status
3. THE Master_Admin SHALL revoke Admin_User privileges from elevated users
4. THE Admin_Interface SHALL require admin user authentication for access
5. WHEN Admin_Users access administrative functions, THE System SHALL log all actions
6. THE System SHALL allow Admin_Users to add and remove beverage types
7. THE System SHALL allow Admin_Users to modify user tick balances
8. THE System SHALL allow Admin_Users to modify user account data
9. THE System SHALL provide comprehensive reporting and analytics to Admin_Users
10. THE System SHALL allow Admin_Users to change system configuration settings

### Requirement 12: Cash Tracking

**User Story:** Als Administrator möchte ich Bargeldflüsse verfolgen können, damit die Kasse immer stimmt.

#### Acceptance Criteria

1. THE System SHALL track all cash payments received
2. THE System SHALL maintain running cash balance
3. THE System SHALL allow Admin_Users to record cash withdrawals with proper documentation
4. THE System SHALL generate cash reconciliation reports for Admin_Users
5. THE System SHALL alert Admin_Users when cash balance discrepancies occur

### Requirement 13: Data Persistence and Logging

**User Story:** Als Systemadministrator möchte ich alle Transaktionen dauerhaft speichern, damit keine Daten verloren gehen.

#### Acceptance Criteria

1. THE System SHALL create immutable transaction logs
2. THE System SHALL persist all user data and balances
3. THE System SHALL backup data regularly
4. THE System SHALL maintain data integrity across system restarts
5. THE System SHALL provide data export functionality

### Requirement 14: Modern User Interface Design

**User Story:** Als Benutzer möchte ich eine moderne und ansprechende Benutzeroberfläche haben, damit die Bedienung des Systems Spaß macht und professionell wirkt.

#### Acceptance Criteria

1. THE System SHALL use a modern, clean visual design with consistent styling
2. THE System SHALL implement responsive design principles for different screen sizes
3. THE System SHALL use intuitive icons and visual elements to enhance usability
4. THE System SHALL provide smooth animations and transitions for user interactions
5. THE System SHALL use a cohesive color scheme that reflects a professional bar environment
6. THE System SHALL ensure high contrast and readability for all text elements
7. THE System SHALL implement modern typography with clear font hierarchy
8. THE System SHALL use card-based layouts for organizing information clearly
9. THE System SHALL provide visual feedback for all user actions (button presses, selections)
10. THE System SHALL implement modern UI patterns like hover effects and focus states
11. THE System SHALL use appropriate spacing and whitespace for visual clarity
12. THE System SHALL ensure the interface looks professional and trustworthy for financial transactions