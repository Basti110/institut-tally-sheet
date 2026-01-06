#!/bin/bash

echo "🚀 Creating test data for Bar Tally System..."

# Start API server on different port
echo "📡 Starting API server on port 3001..."
cargo run --bin bar-tally-api -- --port 3001 &
API_PID=$!

# Wait for server to start
sleep 3

echo "👑 Creating Master Admin..."
curl -s -X POST http://localhost:3001/api/auth/register \
  -H "Content-Type: application/json" \
  -d '{
    "name": "Master Admin",
    "email": "admin@bar.com",
    "fantasy_name": "Admin",
    "password": "admin123",
    "nfc_identifiers": ["ADMIN123"]
  }' || echo "Admin might already exist"

echo "👥 Creating test users..."

# Test User 1
curl -s -X POST http://localhost:3001/api/auth/register \
  -H "Content-Type: application/json" \
  -d '{
    "name": "Max Mustermann",
    "email": "max@bar.com",
    "fantasy_name": "Max",
    "password": "max123",
    "nfc_identifiers": ["MAX123"]
  }' > /dev/null

# Test User 2
curl -s -X POST http://localhost:3001/api/auth/register \
  -H "Content-Type: application/json" \
  -d '{
    "name": "Anna Schmidt",
    "email": "anna@bar.com",
    "fantasy_name": "Anna",
    "password": "anna123",
    "nfc_identifiers": ["ANNA123"]
  }' > /dev/null

# Test User 3
curl -s -X POST http://localhost:3001/api/auth/register \
  -H "Content-Type: application/json" \
  -d '{
    "name": "Test User",
    "email": "test@bar.com",
    "fantasy_name": "Tester",
    "password": "test123",
    "nfc_identifiers": ["TEST123"]
  }' > /dev/null

echo "✅ Test users created!"

# Stop API server
kill $API_PID 2>/dev/null

echo ""
echo "🎉 Test data setup complete!"
echo "📋 Available test accounts:"
echo "  👑 Master Admin: admin@bar.com / admin123 (NFC: ADMIN123)"
echo "  👤 Max Mustermann: max@bar.com / max123 (NFC: MAX123)"
echo "  👤 Anna Schmidt: anna@bar.com / anna123 (NFC: ANNA123)"
echo "  👤 Test User: test@bar.com / test123 (NFC: TEST123)"
echo ""
echo "🖥️  GUI is already running - you can now test the system!"
echo "🌐 For web interface, start: cargo run --bin bar-tally-api -- --port 3001"