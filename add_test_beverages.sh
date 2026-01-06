#!/bin/bash

echo "🍺 Adding test beverages to the database..."

# Add beverages directly to the database
sqlite3 bar_tally.db << 'EOF'
INSERT OR REPLACE INTO beverages (id, name, tick_cost, current_stock, current_bottle_cost, pfand_cost, created_at, updated_at) VALUES
('550e8400-e29b-41d4-a716-446655440001', 'Bier', 2.0, 24, 1.2, 0.25, datetime('now'), datetime('now')),
('550e8400-e29b-41d4-a716-446655440002', 'Wasser', 0.5, 50, 0.3, 0.25, datetime('now'), datetime('now')),
('550e8400-e29b-41d4-a716-446655440003', 'Cola', 1.5, 18, 0.8, 0.25, datetime('now'), datetime('now')),
('550e8400-e29b-41d4-a716-446655440004', 'Kaffee', 1.0, 32, 0.4, 0.0, datetime('now'), datetime('now')),
('550e8400-e29b-41d4-a716-446655440005', 'Wein', 3.0, 12, 2.0, 0.0, datetime('now'), datetime('now'));
EOF

echo "✅ Test beverages added!"
echo "📋 Available beverages:"
echo "  🍺 Bier: 2.0 Ticks (Stock: 24)"
echo "  💧 Wasser: 0.5 Ticks (Stock: 50)"
echo "  🥤 Cola: 1.5 Ticks (Stock: 18)"
echo "  ☕ Kaffee: 1.0 Ticks (Stock: 32)"
echo "  🍷 Wein: 3.0 Ticks (Stock: 12)"
echo ""
echo "🔄 Restart the GUI to see the beverages!"