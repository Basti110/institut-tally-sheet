# Bar Tally System - Modern UI Design System

This directory contains the modern UI design system for the Bar Tally System, implementing a comprehensive set of design tokens, components, and patterns.

## Design System Structure

### Core Files

- **`design-system.slint`** - Core design tokens (colors, typography, spacing, etc.)
- **`components.slint`** - Reusable UI components with modern styling
- **`theme.slint`** - Theme management and responsive design utilities
- **`main.slint`** - Main application screens using the design system

## Design Principles

### Visual Design Philosophy
The Bar Tally System embraces a modern, clean aesthetic that balances functionality with visual appeal. The interface feels professional yet approachable, ensuring users feel confident when making financial transactions while maintaining the casual atmosphere of a bar environment.

### Color Palette
- **Primary**: Deep navy (#1a365d) and warm amber (#d69e2e)
- **Secondary**: Cool gray (#4a5568) for text and subtle elements
- **Accent**: Success green (#38a169), warning orange (#ed8936), error red (#e53e3e)
- **Background**: Clean white (#ffffff) with subtle gray (#f7fafc) for cards

### Typography
- **Font Family**: Modern sans-serif (Inter or system font stack)
- **Hierarchy**: Clear distinction between headings (24px, 20px, 18px) and body text (16px, 14px)
- **Weights**: Regular (400), medium (500), bold (600)
- **Line Heights**: 1.5 for body text, 1.2 for headings

### Spacing System
Based on an 8px grid system for consistent spacing:
- **xs**: 4px (0.5 × base)
- **sm**: 8px (1 × base)
- **md**: 16px (2 × base)
- **lg**: 24px (3 × base)
- **xl**: 32px (4 × base)
- **xxl**: 48px (6 × base)

## Component Library

### ModernButton
Modern button component with hover effects and state management.

**Properties:**
- `text`: Button label
- `primary`: Boolean for primary/secondary styling
- `enabled`: Boolean for enabled/disabled state

**Usage:**
```slint
ModernButton {
    text: "Click Me";
    primary: true;
    clicked => { /* handle click */ }
}
```

### ModernCard
Card component with subtle shadows and hover effects.

**Properties:**
- `hoverable`: Enable hover effects
- `elevated`: Show elevated shadow

**Usage:**
```slint
ModernCard {
    hoverable: true;
    // Content goes here
}
```

### ModernInput
Input field with focus states and validation styling.

**Properties:**
- `text`: Input value (two-way binding)
- `placeholder-text`: Placeholder text
- `input-type`: Input type (text, password, etc.)
- `enabled`: Boolean for enabled/disabled state
- `has-error`: Boolean for error state styling

**Usage:**
```slint
ModernInput {
    text <=> username;
    placeholder-text: "Enter username";
}
```

### ModernIconButton
Icon button for navigation and actions.

**Properties:**
- `icon-text`: Icon character (emoji or Unicode)
- `enabled`: Boolean for enabled/disabled state

**Usage:**
```slint
ModernIconButton {
    icon-text: "⚙️";
    clicked => { /* handle click */ }
}
```

### StatusBadge
Status indicator with color coding.

**Properties:**
- `text`: Badge text
- `status`: Status type ("success", "warning", "error", "default")

**Usage:**
```slint
StatusBadge {
    text: "Active";
    status: "success";
}
```

### SectionHeader
Section header with title and optional subtitle.

**Properties:**
- `title`: Main heading text
- `subtitle`: Optional subtitle text

**Usage:**
```slint
SectionHeader {
    title: "Available Beverages";
    subtitle: "Select your drink";
}
```

## Responsive Design

The design system includes responsive utilities for different screen sizes:

- **Mobile**: < 768px (1 column grid)
- **Tablet**: 768px - 1024px (2 column grid)
- **Desktop**: > 1024px (3 column grid)

## Accessibility Features

- **High Contrast**: WCAG AA compliant color contrast ratios
- **Focus Indicators**: Clear focus states for keyboard navigation
- **Touch Targets**: Minimum 44px touch targets for mobile interaction
- **Reduced Motion**: Support for users who prefer reduced motion
- **Font Scaling**: Support for user font size preferences

## Animation System

- **Fast**: 200ms for quick interactions
- **Medium**: 300ms for standard transitions
- **Slow**: 500ms for complex animations
- **Easing**: ease-out for natural feeling animations

## Theme Support

The design system supports multiple themes:

- **Default**: Light theme with navy and amber colors
- **Dark**: Dark theme for low-light environments
- **High Contrast**: High contrast theme for accessibility

## Implementation Guidelines

### Using the Design System

1. Import the design system and components:
```slint
import { Colors, Typography, Spacing } from "design-system.slint";
import { ModernButton, ModernCard } from "components.slint";
```

2. Use design tokens consistently:
```slint
Rectangle {
    background: Colors.background-card;
    border-radius: BorderRadius.large;
    padding: Spacing.card-padding;
}
```

3. Apply modern styling patterns:
```slint
Text {
    font-size: Typography.heading-medium;
    font-weight: Typography.weight-bold;
    color: Colors.text-primary;
}
```

### Best Practices

1. **Consistency**: Always use design tokens instead of hardcoded values
2. **Accessibility**: Ensure proper contrast ratios and touch target sizes
3. **Performance**: Use animations judiciously, especially on embedded hardware
4. **Responsiveness**: Test on different screen sizes and orientations
5. **Theming**: Support both light and dark themes where possible

## Requirements Validation

This design system implementation validates the following requirements:

- **14.1**: Modern, clean visual design with consistent styling ✅
- **14.2**: Responsive design principles for different screen sizes ✅
- **14.7**: Modern typography with clear font hierarchy ✅
- **14.8**: Card-based layouts for organizing information ✅
- **14.11**: Appropriate spacing and whitespace for visual clarity ✅

The design system provides a solid foundation for building a modern, accessible, and professional user interface for the Bar Tally System.