#!/bin/bash

echo "🚀 Setting up complete Bar Tally System with beverages..."

# Clean start
rm -f bar_tally.db

# Start API server temporarily to create data
echo "📡 Starting API server temporarily..."
cargo run --bin bar-tally-api -- --port 3001 &
API_PID=$!

# Wait for server to start
sleep 4

echo "👑 Creating Master Admin..."
ADMIN_TOKEN=$(curl -s -X POST http://localhost:3001/api/auth/login \
  -H "Content-Type: application/json" \
  -d '{
    "username": "Master Admin",
    "password": "admin123"
  }' | jq -r '.token' 2>/dev/null || echo "")

if [ -z "$ADMIN_TOKEN" ]; then
  # Create admin first
  curl -s -X POST http://localhost:3001/api/users/register \
    -H "Content-Type: application/json" \
    -d '{
      "name": "Master Admin",
      "email": "admin@bar.com",
      "fantasy_name": "Admin",
      "password": "admin123",
      "nfc_identifiers": ["ADMIN123"]
    }' > /dev/null
  
  # Login to get token
  ADMIN_TOKEN=$(curl -s -X POST http://localhost:3001/api/auth/login \
    -H "Content-Type: application/json" \
    -d '{
      "username": "Master Admin",
      "password": "admin123"
    }' | jq -r '.token' 2>/dev/null || echo "")
fi

echo "🍺 Creating beverages..."

# Create beverages
curl -s -X POST http://localhost:3001/api/beverages \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer $ADMIN_TOKEN" \
  -d '{
    "name": "Bier",
    "tick_cost": "2.0",
    "pfand_cost": "0.25"
  }' > /dev/null

curl -s -X POST http://localhost:3001/api/beverages \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer $ADMIN_TOKEN" \
  -d '{
    "name": "Wasser",
    "tick_cost": "0.5",
    "pfand_cost": "0.15"
  }' > /dev/null

curl -s -X POST http://localhost:3001/api/beverages \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer $ADMIN_TOKEN" \
  -d '{
    "name": "Cola",
    "tick_cost": "1.5"
  }' > /dev/null

curl -s -X POST http://localhost:3001/api/beverages \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer $ADMIN_TOKEN" \
  -d '{
    "name": "Kaffee",
    "tick_cost": "1.0"
  }' > /dev/null

curl -s -X POST http://localhost:3001/api/beverages \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer $ADMIN_TOKEN" \
  -d '{
    "name": "Wein",
    "tick_cost": "3.0",
    "pfand_cost": "0.50"
  }' > /dev/null

echo "👥 Creating test users..."

# Create test users
curl -s -X POST http://localhost:3001/api/users/register \
  -H "Content-Type: application/json" \
  -d '{
    "name": "Max Mustermann",
    "email": "max@bar.com",
    "fantasy_name": "Max",
    "password": "max123",
    "nfc_identifiers": ["MAX123"]
  }' > /dev/null

curl -s -X POST http://localhost:3001/api/users/register \
  -H "Content-Type: application/json" \
  -d '{
    "name": "Anna Schmidt",
    "email": "anna@bar.com",
    "fantasy_name": "Anna",
    "password": "anna123",
    "nfc_identifiers": ["ANNA123"]
  }' > /dev/null

# Stop API server
kill $API_PID 2>/dev/null
wait $API_PID 2>/dev/null

echo ""
echo "🎉 Complete system setup finished!"
echo "📋 Available accounts:"
echo "  👑 Master Admin: admin@bar.com / admin123 (NFC: ADMIN123)"
echo "  👤 Max Mustermann: max@bar.com / max123 (NFC: MAX123)"
echo "  👤 Anna Schmidt: anna@bar.com / anna123 (NFC: ANNA123)"
echo ""
echo "🍺 Available beverages:"
echo "  🍺 Bier - 2.0 Ticks (+ 0.25 Pfand)"
echo "  💧 Wasser - 0.5 Ticks (+ 0.15 Pfand)"
echo "  🥤 Cola - 1.5 Ticks"
echo "  ☕ Kaffee - 1.0 Ticks"
echo "  🍷 Wein - 3.0 Ticks (+ 0.50 Pfand)"
echo ""
echo "🚀 Starting complete system now..."