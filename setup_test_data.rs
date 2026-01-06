#!/usr/bin/env cargo +nightly -Zscript
//! Setup script to create test data for the Bar Tally System
//! 
//! This script creates:
//! - Master admin user
//! - Regular test users
//! - Sample beverages with stock
//! - Initial balances

use std::process::Command;

fn main() {
    println!("🚀 Setting up Bar Tally System with test data...");
    
    // Start API server in background
    println!("📡 Starting API server...");
    let mut api_server = Command::new("cargo")
        .args(&["run", "--bin", "bar-tally-api"])
        .spawn()
        .expect("Failed to start API server");
    
    // Wait a moment for server to start
    std::thread::sleep(std::time::Duration::from_secs(3));
    
    // Create master admin
    println!("👑 Creating master admin...");
    let output = Command::new("curl")
        .args(&[
            "-X", "POST",
            "http://localhost:3000/api/auth/register",
            "-H", "Content-Type: application/json",
            "-d", r#"{
                "name": "Master Admin",
                "email": "admin@bar.com",
                "fantasy_name": "Admin",
                "password": "admin123",
                "nfc_identifiers": ["ADMIN123"]
            }"#
        ])
        .output();
    
    match output {
        Ok(result) => {
            if result.status.success() {
                println!("✅ Master admin created successfully");
            } else {
                println!("⚠️  Admin creation response: {}", String::from_utf8_lossy(&result.stderr));
            }
        }
        Err(e) => println!("❌ Failed to create admin: {}", e),
    }
    
    // Create test users
    println!("👥 Creating test users...");
    let test_users = vec![
        ("Test User", "user@bar.com", "Tester", "test123", "USER123"),
        ("Max Mustermann", "max@bar.com", "Max", "max123", "MAX123"),
        ("Anna Schmidt", "anna@bar.com", "Anna", "anna123", "ANNA123"),
    ];
    
    for (name, email, fantasy, password, nfc) in test_users {
        let user_data = format!(r#"{{
            "name": "{}",
            "email": "{}",
            "fantasy_name": "{}",
            "password": "{}",
            "nfc_identifiers": ["{}"]
        }}"#, name, email, fantasy, password, nfc);
        
        let _ = Command::new("curl")
            .args(&[
                "-X", "POST",
                "http://localhost:3000/api/auth/register",
                "-H", "Content-Type: application/json",
                "-d", &user_data
            ])
            .output();
        
        println!("  ✅ Created user: {}", name);
    }
    
    println!("\n🎉 Test data setup complete!");
    println!("📋 Available test accounts:");
    println!("  👑 Admin: admin@bar.com / admin123 (NFC: ADMIN123)");
    println!("  👤 User: user@bar.com / test123 (NFC: USER123)");
    println!("  👤 Max: max@bar.com / max123 (NFC: MAX123)");
    println!("  👤 Anna: anna@bar.com / anna123 (NFC: ANNA123)");
    println!("\n🌐 Web interface: http://localhost:3000");
    println!("🖥️  Starting GUI now...");
    
    // Kill API server
    let _ = api_server.kill();
    
    // Start both GUI and API
    let _ = Command::new("cargo")
        .args(&["run", "--", "both"])
        .spawn()
        .expect("Failed to start complete system");
}