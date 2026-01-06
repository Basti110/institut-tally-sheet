# Design Document: Bar Tally System

## Overview

The Bar Tally System is a comprehensive point-of-sale and inventory management system designed for bars and similar establishments. Built in Rust for Orange Pi hardware, it provides both local GUI access and web-based remote management. The system handles user authentication via NFC, beverage inventory tracking, payment processing, and administrative functions with a hierarchical permission system.

## Architecture

The system follows a modular architecture with clear separation of concerns:

```mermaid
graph TB
    subgraph "Presentation Layer"
        SLINT[Slint GUI Application]
        WEB[Web Interface]
    end
    
    subgraph "Application Layer"
        AUTH[Authentication Service]
        USER[User Management]
        STOCK[Stock Management]
        TRANS[Transaction Processing]
        PAY[Payment Processing]
        ADMIN[Admin Services]
    end
    
    subgraph "Infrastructure Layer"
        DB[(SQLite Database)]
        NFC[NFC Reader]
        PAYPAL[PayPal API]
    end
    
    SLINT --> AUTH
    WEB --> AUTH
    AUTH --> USER
    USER --> DB
    STOCK --> DB
    TRANS --> STOCK
    TRANS --> USER
    PAY --> PAYPAL
    PAY --> DB
    AUTH --> NFC
    ADMIN --> USER
    ADMIN --> STOCK
```

### Technology Stack

- **GUI Framework**: Slint for native GUI on Orange Pi (lightweight, efficient for embedded devices)
- **Web Framework**: Axum for REST API endpoints and web interface
- **Database**: SQLite with SQLx for async database operations
- **NFC Integration**: Custom Rust bindings to libnfc for NFC card reading
- **Payment Processing**: PayPal REST API integration
- **Runtime**: Tokio async runtime for concurrent operations

## User Interface Design

### Design Philosophy

The Bar Tally System embraces a modern, clean aesthetic that balances functionality with visual appeal. The interface should feel professional yet approachable, ensuring users feel confident when making financial transactions while maintaining the casual atmosphere of a bar environment.

### Visual Design System

#### Color Palette
- **Primary Colors**: Deep navy (#1a365d) and warm amber (#d69e2e) for main interface elements
- **Secondary Colors**: Cool gray (#4a5568) for text and subtle elements
- **Accent Colors**: Success green (#38a169), warning orange (#ed8936), error red (#e53e3e)
- **Background**: Clean white (#ffffff) with subtle gray (#f7fafc) for cards and sections
- **Text**: High contrast dark gray (#2d3748) for primary text, medium gray (#4a5568) for secondary

#### Typography
- **Primary Font**: Modern sans-serif (Inter or system font stack)
- **Hierarchy**: Clear distinction between headings (24px, 20px, 18px) and body text (16px, 14px)
- **Weight**: Regular (400) for body text, medium (500) for emphasis, bold (600) for headings
- **Line Height**: 1.5 for body text, 1.2 for headings for optimal readability

#### Spacing and Layout
- **Grid System**: 8px base unit for consistent spacing
- **Margins**: 16px, 24px, 32px for different hierarchy levels
- **Card Padding**: 24px internal padding for content cards
- **Button Spacing**: 12px vertical, 24px horizontal padding
- **Border Radius**: 8px for cards, 6px for buttons, 4px for input fields

### Component Design Standards

#### Buttons
- **Primary Buttons**: Solid background with primary color, white text, subtle shadow
- **Secondary Buttons**: Outlined style with primary color border and text
- **Hover States**: Slight color darkening and elevation increase
- **Active States**: Pressed appearance with reduced elevation
- **Disabled States**: Reduced opacity (0.5) and no hover effects

#### Cards and Containers
- **Beverage Cards**: Clean white background, subtle border, hover elevation
- **Information Cards**: Light gray background for secondary information
- **Interactive Cards**: Hover effects with slight elevation and border color change
- **Shadows**: Subtle drop shadows (0 2px 4px rgba(0,0,0,0.1)) for depth

#### Input Fields
- **Style**: Clean borders with focus states in primary color
- **Validation**: Clear error states with red borders and helpful error messages
- **Placeholders**: Medium gray text with helpful guidance
- **Labels**: Clear, positioned above inputs with adequate spacing

#### Icons and Visual Elements
- **Icon Style**: Consistent outline-style icons (Feather or Heroicons)
- **Size**: 20px for inline icons, 24px for standalone icons
- **Color**: Match text color or use accent colors for status indicators
- **Beverage Icons**: Emoji or custom icons for visual recognition (🍺, 🥤, ☕, etc.)

### Screen-Specific Design Guidelines

#### Main Screen Layout

```
┌─────────────────────────────────────────────────────────────┐
│                    Bar Tally System                        │
│                   [Modern Header Bar]                      │
├─────────────────────────────────────────────────────────────┤
│  👤 Max Mustermann              💰 12.5 Ticks ✅          │
│  [User info card with modern styling]                      │
├─────────────────────────────────────────────────────────────┤
│                                                             │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐         │
│  │    🍺 Bier  │  │   💧 Wasser │  │   🥤 Cola   │         │
│  │    2.0 €    │  │    0.5 €    │  │    1.5 €    │         │
│  │  Vorrat: 24 │  │  Vorrat: 50 │  │  Vorrat: 18 │         │
│  │ [Modern card│  │ [Modern card│  │ [Modern card│         │
│  │  with hover │  │  with hover │  │  with hover │         │
│  │   effects]  │  │   effects]  │  │   effects]  │         │
│  └─────────────┘  └─────────────┘  └─────────────┘         │
│                                                             │
│  [Additional beverage cards in responsive grid]            │
│                                                             │
├─────────────────────────────────────────────────────────────┤
│                    Payment Methods                          │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐         │
│  │ 💳 NFC Scan │  │ 💰 Bargeld  │  │ 🌐 PayPal   │         │
│  │   Zahlung   │  │   Zahlung   │  │   Zahlung   │         │
│  │[Modern btn] │  │[Modern btn] │  │[Modern btn] │         │
│  └─────────────┘  └─────────────┘  └─────────────┘         │
│                                                             │
│                   Prepaid Cards                             │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐         │
│  │ 🎫 10€ Card │  │ 🎫 20€ Card │  │ 🎫 50€ Card │         │
│  │ 10€ → 11🍺  │  │ 20€ → 22🍺  │  │ 50€ → 55🍺  │         │
│  │[Accent card]│  │[Accent card]│  │[Accent card]│         │
│  └─────────────┘  └─────────────┘  └─────────────┘         │
│                                                             │
├─────────────────────────────────────────────────────────────┤
│  [👤 Profil]  [📊 Verlauf]  [⚙️ Admin]  [🚪 Abmelden]     │
│  [Modern navigation bar with consistent styling]           │
└─────────────────────────────────────────────────────────────┘
```

#### Login Screen Design

```
┌─────────────────────────────────────────────────────────────┐
│                    Bar Tally System                        │
│                   [Elegant Header]                         │
├─────────────────────────────────────────────────────────────┤
│                                                             │
│                    Welcome Back                             │
│                [Friendly greeting]                          │
│                                                             │
│              ┌─────────────────────────────┐                │
│              │     💳 NFC Authentication  │                │
│              │                             │                │
│              │    Place your card here     │                │
│              │   [Animated NFC indicator]  │                │
│              │                             │                │
│              └─────────────────────────────┘                │
│                                                             │
│                        or                                   │
│                                                             │
│  Username      ┌─────────────────────────────┐             │
│                │ Enter your username         │             │
│                └─────────────────────────────┘             │
│                                                             │
│  ┌─────────────────────────────┐  ┌─────────────────────────┐│
│  │    📧 Send Email           │  │    🔑 Use Password     ││
│  │    (Forgot tag?)           │  │                        ││
│  │  [Secondary button]        │  │  [Primary button]      ││
│  └─────────────────────────────┘  └─────────────────────────┘│
│                                                             │
│  Password      ┌─────────────────────────────┐             │
│                │ ••••••••••••••••••••••••••• │             │
│                └─────────────────────────────┘             │
│                                                             │
│                ┌─────────────────────────────┐             │
│                │        Sign In             │             │
│                │    [Primary button]        │             │
│                └─────────────────────────────┘             │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

### Responsive Design Considerations

#### Mobile/Tablet Adaptations
- **Grid Layout**: Responsive grid that adapts from 3 columns to 2 or 1 based on screen size
- **Touch Targets**: Minimum 44px touch targets for mobile interaction
- **Typography**: Scalable font sizes that remain readable on smaller screens
- **Navigation**: Collapsible navigation for mobile with hamburger menu if needed

#### Accessibility Features
- **High Contrast**: Ensure WCAG AA compliance for color contrast ratios
- **Focus Indicators**: Clear focus states for keyboard navigation
- **Screen Reader Support**: Proper ARIA labels and semantic HTML
- **Font Scaling**: Support for user font size preferences

### Animation and Interaction Design

#### Micro-Interactions
- **Button Feedback**: Subtle scale and color transitions on interaction
- **Card Hover**: Gentle elevation increase and shadow enhancement
- **Loading States**: Elegant loading spinners and skeleton screens
- **Success Feedback**: Brief success animations for completed actions

#### Transitions
- **Duration**: 200-300ms for most transitions (fast enough to feel responsive)
- **Easing**: Use ease-out for natural feeling animations
- **Page Transitions**: Smooth transitions between different screens
- **State Changes**: Animated transitions for balance updates and stock changes

### Implementation Guidelines

#### Slint-Specific Considerations
- **Custom Components**: Create reusable components for buttons, cards, and input fields
- **Theme System**: Implement consistent theming across all components
- **Performance**: Optimize animations and effects for embedded hardware
- **Touch Support**: Ensure all interactive elements work well with touch input

#### Web Interface Consistency
- **Shared Design Language**: Maintain visual consistency between GUI and web interfaces
- **CSS Framework**: Use modern CSS with custom properties for theming
- **Progressive Enhancement**: Ensure functionality works without JavaScript
- **Mobile-First**: Design web interface with mobile-first approach

This modern design system ensures the Bar Tally System feels contemporary, professional, and enjoyable to use while maintaining the functionality required for a financial transaction system.

## Components and Interfaces

### Core Services

#### Slint GUI Application
```rust
pub struct SlintApp {
    ui: AppWindow,
    auth_service: Arc<AuthService>,
    transaction_processor: Arc<TransactionProcessor>,
    user_manager: Arc<UserManager>,
    stock_manager: Arc<StockManager>,
}

impl SlintApp {
    pub fn new() -> Self;
    pub fn run(&self) -> Result<(), SlintError>;
    pub fn handle_nfc_scan(&self, nfc_id: String);
    pub fn handle_beverage_selection(&self, beverage_id: Uuid, quantity: i32);
    pub fn handle_payment(&self, payment_type: PaymentType, amount: Decimal);
}
```

#### Authentication Service
```rust
pub struct AuthService {
    nfc_reader: NfcReader,
    user_manager: Arc<UserManager>,
    email_service: EmailService,
    pending_sessions: Arc<Mutex<HashMap<String, PendingSession>>>,
}

#[derive(Debug, Clone)]
pub struct PendingSession {
    pub user_id: Uuid,
    pub confirmation_token: String,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

impl AuthService {
    pub async fn authenticate_nfc(&self, nfc_id: &str) -> Result<User, AuthError>;
    pub async fn authenticate_credentials(&self, username: &str, password: &str) -> Result<User, AuthError>;
    pub async fn initiate_email_confirmation(&self, username: &str) -> Result<String, AuthError>;
    pub async fn confirm_email_token(&self, token: &str) -> Result<User, AuthError>;
    pub async fn get_pending_session(&self, token: &str) -> Result<PendingSession, AuthError>;
}
```

#### User Manager
```rust
pub struct UserManager {
    db: Arc<SqlitePool>,
}

impl UserManager {
    pub async fn create_user(&self, user_data: CreateUserRequest) -> Result<User, UserError>;
    pub async fn get_user_by_id(&self, user_id: Uuid) -> Result<User, UserError>;
    pub async fn update_tick_balance(&self, user_id: Uuid, amount: Decimal) -> Result<(), UserError>;
    pub async fn elevate_to_admin(&self, user_id: Uuid, elevated_by: Uuid) -> Result<(), UserError>;
}
```

#### Stock Manager
```rust
pub struct StockManager {
    db: Arc<SqlitePool>,
}

impl StockManager {
    pub async fn add_beverage_type(&self, beverage: CreateBeverageRequest) -> Result<Beverage, StockError>;
    pub async fn update_stock(&self, beverage_id: Uuid, quantity_change: i32, reason: String, admin_id: Uuid) -> Result<(), StockError>;
    pub async fn add_stock_with_pricing(&self, beverage_id: Uuid, quantity: i32, case_price: Decimal, bottles_per_case: i32, admin_id: Uuid) -> Result<(), StockError>;
    pub async fn update_beverage_price(&self, beverage_id: Uuid, new_tick_cost: Decimal, admin_id: Uuid) -> Result<(), StockError>;
    pub async fn get_current_stock(&self, beverage_id: Uuid) -> Result<i32, StockError>;
    pub async fn get_price_at_time(&self, beverage_id: Uuid, timestamp: DateTime<Utc>) -> Result<Decimal, StockError>;
    pub async fn calculate_profit_margin(&self, beverage_id: Uuid) -> Result<Decimal, StockError>;
    pub async fn get_cost_history(&self, beverage_id: Uuid) -> Result<Vec<BeverageCostHistory>, StockError>;
    pub async fn get_price_history(&self, beverage_id: Uuid) -> Result<Vec<BeveragePriceHistory>, StockError>;
}
```

#### Transaction Processor
```rust
pub struct TransactionProcessor {
    db: Arc<SqlitePool>,
    stock_manager: Arc<StockManager>,
    user_manager: Arc<UserManager>,
}

impl TransactionProcessor {
    pub async fn process_beverage_purchase(&self, user_id: Uuid, beverage_id: Uuid, quantity: i32) -> Result<Transaction, TransactionError>;
    pub async fn revert_transaction(&self, transaction_id: Uuid, user_id: Uuid) -> Result<(), TransactionError>;
}
```

#### Payment Processor
```rust
pub struct PaymentProcessor {
    db: Arc<SqlitePool>,
    paypal_client: PayPalClient,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrepaidCard {
    pub id: Uuid,
    pub name: String,
    pub cost_ticks: Decimal, // How much user pays
    pub bonus_ticks: Decimal, // How much user receives
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

impl PaymentProcessor {
    pub async fn process_paypal_payment(&self, user_id: Uuid, amount: Decimal) -> Result<Payment, PaymentError>;
    pub async fn process_cash_payment(&self, user_id: Uuid, amount: Decimal, admin_id: Uuid) -> Result<Payment, PaymentError>;
    pub async fn purchase_prepaid_card(&self, user_id: Uuid, card_id: Uuid, payment_method: PaymentMethod) -> Result<Payment, PaymentError>;
    pub async fn get_available_prepaid_cards(&self) -> Result<Vec<PrepaidCard>, PaymentError>;
}
```

### Data Models

#### User Model
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub fantasy_name: String,
    pub password_hash: String,
    pub tick_balance: Decimal,
    pub is_admin: bool,
    pub nfc_identifiers: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
```

#### Beverage Model
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Beverage {
    pub id: Uuid,
    pub name: String,
    pub tick_cost: Decimal, // Current selling price in ticks
    pub current_stock: i32,
    pub current_bottle_cost: Option<Decimal>, // Current cost per bottle for profit calculation
    pub pfand_cost: Option<Decimal>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeverageCostHistory {
    pub id: Uuid,
    pub beverage_id: Uuid,
    pub case_price: Decimal,
    pub bottles_per_case: i32,
    pub bottle_cost: Decimal, // Calculated: case_price / bottles_per_case
    pub effective_from: DateTime<Utc>,
    pub created_by: Uuid, // Admin who set this price
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeveragePriceHistory {
    pub id: Uuid,
    pub beverage_id: Uuid,
    pub tick_cost: Decimal, // Selling price in ticks at this time
    pub effective_from: DateTime<Utc>,
    pub effective_until: Option<DateTime<Utc>>, // NULL for current price
    pub created_by: Uuid, // Admin who set this price
}
```

#### Transaction Model
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: Uuid,
    pub user_id: Uuid,
    pub beverage_id: Option<Uuid>,
    pub transaction_type: TransactionType,
    pub amount: Decimal, // Amount in real currency (EUR)
    pub tick_amount: Decimal, // Amount in ticks
    pub tick_price_at_time: Option<Decimal>, // Price per tick when transaction occurred
    pub beverage_price_at_time: Option<Decimal>, // Beverage price in ticks when purchased
    pub description: String,
    pub is_reverted: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransactionType {
    BeveragePurchase,
    TickPurchase,
    PrepaidCardPurchase,
    PayPalPayment,
    CashPayment,
    AdminAdjustment,
    InterestCharge,
    PfandDeposit,
    PfandReturn,
}
```

#### Stock Log Model
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StockLog {
    pub id: Uuid,
    pub beverage_id: Uuid,
    pub admin_id: Uuid,
    pub quantity_before: i32,
    pub quantity_after: i32,
    pub quantity_change: i32,
    pub reason: String,
    pub case_price: Option<Decimal>, // Price paid for case (if adding stock)
    pub bottles_per_case: Option<i32>, // Bottles per case (if adding stock)
    pub calculated_bottle_cost: Option<Decimal>, // Calculated cost per bottle
    pub created_at: DateTime<Utc>,
}
```

### API Endpoints

#### Authentication Endpoints
- `POST /api/auth/nfc` - Authenticate via NFC
- `POST /api/auth/login` - Authenticate via username/password
- `POST /api/auth/email-confirm` - Initiate email confirmation for username-only login
- `POST /api/auth/email-verify` - Verify email confirmation token
- `GET /api/auth/session-status` - Check pending session status
- `POST /api/auth/logout` - End user session

#### User Management Endpoints
- `GET /api/users/profile` - Get current user profile
- `PUT /api/users/profile` - Update user profile
- `GET /api/users/balance` - Get current tick balance
- `GET /api/users/transactions` - Get transaction history

#### Beverage and Stock Endpoints
- `GET /api/beverages` - List all beverages with stock
- `POST /api/beverages` - Create new beverage (admin only)
- `PUT /api/beverages/{id}/stock` - Update stock levels (admin only)
- `GET /api/stock/logs` - Get stock change history (admin only)

#### Transaction Endpoints
- `POST /api/transactions/purchase` - Purchase beverage
- `POST /api/transactions/revert/{id}` - Revert transaction
- `GET /api/transactions/history` - Get transaction history

#### Payment Endpoints
- `POST /api/payments/paypal` - Process PayPal payment
- `POST /api/payments/cash` - Process cash payment (admin only)
- `GET /api/payments/prepaid-cards` - Get available prepaid card options
- `POST /api/payments/prepaid-card` - Purchase prepaid card

#### Admin Endpoints
- `POST /api/admin/users/{id}/elevate` - Elevate user to admin
- `POST /api/admin/users/{id}/adjust-balance` - Adjust user balance
- `GET /api/admin/reports/cash` - Cash reconciliation report
- `GET /api/admin/reports/analytics` - System analytics

## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system-essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

Now I need to analyze the acceptance criteria to determine which ones can be tested as properties:

### Converting EARS to Properties

Based on the prework analysis, I'll convert the testable acceptance criteria into universally quantified properties, consolidating redundant properties for efficiency:

**Property 1: User Creation Completeness**
*For any* valid user creation request, the system should create a user with a unique ID and store all required fields (name, email, password, fantasy name) with an initial tick balance of zero.
**Validates: Requirements 1.2, 1.4, 1.5**

**Property 2: NFC Authentication Consistency**
*For any* valid NFC identifier associated with a user account, NFC authentication should successfully identify the correct user and grant appropriate access permissions.
**Validates: Requirements 2.1, 2.3, 2.5**

**Property 3: Stock Operation Integrity**
*For any* stock modification by an admin user, the system should immediately update stock levels, create an immutable log entry with all required details (date, time, quantities, reason, pricing information), and maintain accurate current stock levels.
**Validates: Requirements 3.1, 3.2, 3.3, 3.6, 3.7, 3.8, 3.9, 3.10**

**Property 4: Admin Access Control**
*For any* administrative function, the system should only allow access to users with admin privileges and reject access attempts by non-admin users.
**Validates: Requirements 3.4, 9.4, 11.4**

**Property 5: Transaction Processing Consistency**
*For any* beverage purchase transaction, the system should deduct the correct tick amount from the user's balance, support fractional costs, allow negative balances, and update the balance immediately.
**Validates: Requirements 4.2, 4.3, 4.4, 4.5**

**Property 6: Payment Processing Correctness**
*For any* successful payment (cash, PayPal, or prepaid card), the system should increase the user's tick balance by the appropriate amount (including bonus ticks for prepaid cards) and create a permanent transaction record.
**Validates: Requirements 5.2, 5.3, 5.4, 5.6, 5.7, 5.8**

**Property 7: Pricing Configuration Consistency**
*For any* tick cost change by admin users, the system should apply new pricing to future transactions while maintaining historical pricing for existing balances, and for any case price entry, the system should correctly calculate bottle cost and apply it to profit calculations. For any beverage price change, the system should create a price history entry and store the exact price at transaction time.
**Validates: Requirements 6.1, 6.2, 6.3, 6.6, 6.7, 6.8, 6.9, 6.10, 6.11, 6.12**

**Property 8: Interest Calculation Accuracy**
*For any* user with non-zero tick balance, the system should calculate interest correctly based on configurable rates and time periods, applying charges for negative balances and bonuses for positive balances.
**Validates: Requirements 7.1, 7.2, 7.5**

**Property 9: Pfand System Correctness**
*For any* Pfand deposit or redemption, the system should accurately track deposits and allow proper redemption with correct balance adjustments.
**Validates: Requirements 7.3, 7.4**

**Property 10: Transaction Reversal Correctness**
*For any* transaction reversal by the original user within the allowed timeframe, the system should restore previous balances accurately and create an audit trail entry.
**Validates: Requirements 8.1, 8.2, 8.3, 8.4**

**Property 11: Authentication Method Equivalence**
*For any* user account, NFC authentication, name/password authentication, and name/email confirmation should provide equivalent access to the same user account and permissions.
**Validates: Requirements 9.3**

**Property 21: Email Confirmation Session Management**
*For any* email confirmation session, the system should maintain session state, allow beverage purchases during active confirmation, and automatically expire sessions after the configured timeout.
**Validates: Requirements 2.6, 2.7, 2.8, 9.7, 9.8, 9.9**

**Property 12: Session Management Consistency**
*For any* user session, the system should automatically terminate the session after the configured inactivity timeout period.
**Validates: Requirements 9.5**

**Property 13: Master Admin Uniqueness**
*For any* system state, there should be exactly one Master_Admin account with the ability to elevate and revoke admin privileges for other users.
**Validates: Requirements 11.1, 11.2, 11.3**

**Property 14: Admin Action Logging**
*For any* administrative action performed by admin users, the system should create a complete audit log entry with timestamp, admin ID, and action details.
**Validates: Requirements 11.5**

**Property 15: Admin Functionality Access**
*For any* admin user, the system should allow modification of beverage types, user balances, account data, and system configuration settings.
**Validates: Requirements 11.6, 11.7, 11.8, 11.10**

**Property 16: Cash Balance Accuracy**
*For any* cash transaction (payment or withdrawal), the system should maintain an accurate running cash balance and properly record all cash movements with admin documentation.
**Validates: Requirements 12.1, 12.2, 12.3**

**Property 17: Data Integrity Preservation**
*For any* system operation, transaction logs should remain immutable, all user data should persist correctly, and data consistency should be maintained across system restarts.
**Validates: Requirements 13.1, 13.2, 13.4**

**Property 18: Data Export Consistency**
*For any* data export operation, the exported data should exactly match the stored data in the system.
**Validates: Requirements 13.5**

**Property 19: Input Validation Completeness**
*For any* user data modification, the system should validate all required fields and reject invalid input while maintaining data integrity.
**Validates: Requirements 1.6, 3.5**

**Property 20: Web Interface Functionality Parity**
*For any* account modification operation, the web interface should provide equivalent functionality to the local interface for user account management.
**Validates: Requirements 10.3**

**Property 22: Case Price Calculation Accuracy**
*For any* case price and bottle count entry, the system should correctly calculate bottle cost as case_price divided by bottles_per_case and apply this cost to all bottles added until the price is changed again.
**Validates: Requirements 6.6, 6.7, 6.8**

**Property 23: Prepaid Card Bonus Calculation**
*For any* prepaid card purchase, the system should credit the user with the correct bonus amount (e.g., 11 ticks for a 10-tick card) and record the transaction with the correct payment and bonus amounts.
**Validates: Requirements 5.6, 5.7, 5.8, 5.9**

**Property 24: Historical Price Accuracy**
*For any* beverage transaction, the system should record the exact selling price and tick cost at the time of transaction, allowing accurate profit calculations and historical analysis.
**Validates: Requirements 6.10, 6.11, 6.12**

**Property 25: Modern UI Design Consistency**
*For any* user interface element, the system should apply consistent modern styling including proper color schemes, typography, spacing, and interactive feedback to ensure a professional and cohesive user experience.
**Validates: Requirements 14.1, 14.2, 14.3, 14.4, 14.5, 14.6, 14.7, 14.8, 14.9, 14.10, 14.11, 14.12** historical price queries and profit calculations.
**Validates: Requirements 6.10, 6.11, 6.12**

## Error Handling

The system implements comprehensive error handling across all layers:

### Authentication Errors
- Invalid NFC identifiers return appropriate error responses
- Failed login attempts are logged and rate-limited
- Session timeouts are handled gracefully with user notification

### Transaction Errors
- Insufficient stock prevents beverage purchases
- Invalid transaction amounts are rejected
- Payment processing failures are logged and user-friendly errors returned

### Database Errors
- Connection failures trigger automatic retry mechanisms
- Transaction rollbacks ensure data consistency
- Backup restoration procedures for data recovery

### Hardware Errors
- NFC reader failures fall back to manual authentication
- Network connectivity issues enable offline mode with sync capabilities
- Hardware monitoring alerts administrators to system issues

## Testing Strategy

The system employs a dual testing approach combining unit tests and property-based tests for comprehensive coverage:

### Unit Testing
- **Specific Examples**: Test concrete scenarios like user creation with valid data
- **Edge Cases**: Test boundary conditions like zero stock levels, maximum tick balances
- **Error Conditions**: Test invalid inputs, authentication failures, payment processing errors
- **Integration Points**: Test database connections, NFC reader integration, PayPal API calls

### Property-Based Testing
- **Universal Properties**: Test properties that must hold across all valid inputs using randomized test data
- **Configuration**: Minimum 100 iterations per property test to ensure thorough coverage
- **Test Framework**: Use `proptest` crate for property-based testing in Rust
- **Property Validation**: Each property test references its corresponding design document property

**Property Test Configuration Example**:
```rust
// Feature: bar-tally-system, Property 1: User Creation Completeness
#[proptest]
fn test_user_creation_completeness(
    name: String,
    email: String,
    password: String,
    fantasy_name: String
) {
    // Test that user creation with valid data produces complete user record
}
```

### Testing Balance
- **Focus Areas**: Property tests handle comprehensive input coverage and universal correctness
- **Unit Test Scope**: Specific examples, integration testing, and error condition validation
- **Complementary Coverage**: Both testing approaches are necessary for complete system validation

The testing strategy ensures that both specific functionality works correctly (unit tests) and that universal system properties hold across all possible inputs (property tests), providing confidence in system correctness and reliability.