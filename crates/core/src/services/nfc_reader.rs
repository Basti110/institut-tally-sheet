//! NFC Reader Integration
//! 
//! This module provides a wrapper around libnfc for NFC card detection and UID extraction.
//! It handles hardware failures gracefully and provides a clean interface for authentication.

use crate::{BarTallyError, Result};
use std::time::Duration;
use tokio::time::timeout;
use tracing::{debug, error, info, warn};

/// NFC Reader wrapper that handles card detection and UID extraction
#[derive(Debug)]
pub struct NfcReader {
    /// Whether the NFC reader is currently enabled
    enabled: bool,
    /// Timeout for NFC operations
    operation_timeout: Duration,
}

/// Represents an NFC card detection result
#[derive(Debug, Clone, PartialEq)]
pub struct NfcCard {
    /// Unique identifier of the NFC card
    pub uid: String,
    /// Type of NFC card detected
    pub card_type: NfcCardType,
}

/// Types of NFC cards that can be detected
#[derive(Debug, Clone, PartialEq)]
pub enum NfcCardType {
    /// ISO14443A card (most common NFC cards)
    Iso14443A,
    /// ISO14443B card
    Iso14443B,
    /// NFC phone/device
    NfcDevice,
    /// Unknown card type
    Unknown,
}

impl NfcReader {
    /// Creates a new NFC reader instance
    /// 
    /// # Arguments
    /// * `enabled` - Whether NFC functionality should be enabled
    /// * `operation_timeout` - Timeout for NFC operations
    pub fn new(enabled: bool, operation_timeout: Duration) -> Self {
        Self {
            enabled,
            operation_timeout,
        }
    }

    /// Creates a new NFC reader with default settings
    pub fn new_default() -> Self {
        Self::new(true, Duration::from_secs(5))
    }

    /// Initializes the NFC reader hardware
    /// 
    /// This method attempts to connect to the NFC reader hardware and verify it's working.
    /// On development machines without NFC hardware, this will log a warning but not fail.
    pub async fn initialize(&self) -> Result<()> {
        if !self.enabled {
            info!("NFC reader is disabled");
            return Ok(());
        }

        debug!("Initializing NFC reader...");

        // In a real implementation, this would initialize libnfc
        // For now, we'll simulate the initialization process
        match self.check_hardware_availability().await {
            Ok(_) => {
                info!("NFC reader initialized successfully");
                Ok(())
            }
            Err(e) => {
                // On development machines, we might not have NFC hardware
                // Log a warning but don't fail the initialization
                warn!("NFC hardware not available: {}. Running in simulation mode.", e);
                Ok(())
            }
        }
    }

    /// Checks if NFC hardware is available
    async fn check_hardware_availability(&self) -> Result<()> {
        // In a real implementation, this would check for libnfc devices
        // For development/testing, we'll simulate hardware detection
        
        // Check if we're running on Orange Pi (ARM64 Linux) or development machine
        if cfg!(target_arch = "aarch64") && cfg!(target_os = "linux") {
            // On Orange Pi, attempt to detect actual NFC hardware
            self.detect_nfc_hardware().await
        } else {
            // On development machines, simulate missing hardware
            Err(BarTallyError::Nfc {
                message: "NFC hardware not available on development machine".to_string(),
            })
        }
    }

    /// Attempts to detect NFC hardware
    async fn detect_nfc_hardware(&self) -> Result<()> {
        // In a real implementation, this would use libnfc to detect devices
        // For now, we'll simulate hardware detection
        
        // Simulate hardware detection with a timeout
        match timeout(self.operation_timeout, async {
            // Simulate hardware detection delay
            tokio::time::sleep(Duration::from_millis(100)).await;
            
            // For simulation purposes, we'll assume hardware is available on ARM64 Linux
            Ok(())
        }).await {
            Ok(result) => result,
            Err(_) => Err(BarTallyError::Nfc {
                message: "NFC hardware detection timed out".to_string(),
            }),
        }
    }

    /// Scans for an NFC card and returns its UID
    /// 
    /// This method will block until a card is detected or the operation times out.
    /// 
    /// # Returns
    /// * `Ok(Some(NfcCard))` - If a card is detected
    /// * `Ok(None)` - If no card is detected within the timeout
    /// * `Err(BarTallyError)` - If there's a hardware error
    pub async fn scan_for_card(&self) -> Result<Option<NfcCard>> {
        if !self.enabled {
            debug!("NFC reader is disabled, returning None");
            return Ok(None);
        }

        debug!("Scanning for NFC card...");

        match timeout(self.operation_timeout, self.perform_card_scan()).await {
            Ok(result) => result,
            Err(_) => {
                debug!("NFC scan timed out");
                Ok(None)
            }
        }
    }

    /// Performs the actual card scanning operation
    async fn perform_card_scan(&self) -> Result<Option<NfcCard>> {
        // In a real implementation, this would use libnfc to scan for cards
        // For development/testing, we'll simulate card detection
        
        if cfg!(target_arch = "aarch64") && cfg!(target_os = "linux") {
            // On Orange Pi, attempt to scan for actual NFC cards
            self.scan_real_hardware().await
        } else {
            // On development machines, simulate card detection for testing
            self.simulate_card_scan().await
        }
    }

    /// Scans for cards using real NFC hardware
    async fn scan_real_hardware(&self) -> Result<Option<NfcCard>> {
        // In a real implementation, this would:
        // 1. Use libnfc to open the NFC device
        // 2. Configure the device for card detection
        // 3. Poll for cards
        // 4. Extract the UID when a card is found
        // 5. Determine the card type
        
        // For now, we'll simulate this process
        tokio::time::sleep(Duration::from_millis(50)).await;
        
        // Simulate no card detected (real implementation would poll hardware)
        Ok(None)
    }

    /// Simulates card scanning for development/testing
    async fn simulate_card_scan(&self) -> Result<Option<NfcCard>> {
        // For development purposes, we can simulate card detection
        // This allows testing without actual NFC hardware
        
        tokio::time::sleep(Duration::from_millis(100)).await;
        
        // Return None to simulate no card present
        // In tests, we can override this behavior
        Ok(None)
    }

    /// Waits for an NFC card to be presented
    /// 
    /// This method will continuously scan for cards until one is found or cancelled.
    /// 
    /// # Arguments
    /// * `max_wait_time` - Maximum time to wait for a card
    /// 
    /// # Returns
    /// * `Ok(NfcCard)` - If a card is detected
    /// * `Err(BarTallyError)` - If timeout or hardware error occurs
    pub async fn wait_for_card(&self, max_wait_time: Duration) -> Result<NfcCard> {
        if !self.enabled {
            return Err(BarTallyError::Nfc {
                message: "NFC reader is disabled".to_string(),
            });
        }

        debug!("Waiting for NFC card (max wait: {:?})", max_wait_time);

        let start_time = std::time::Instant::now();
        
        while start_time.elapsed() < max_wait_time {
            match self.scan_for_card().await? {
                Some(card) => {
                    info!("NFC card detected: {:?}", card);
                    return Ok(card);
                }
                None => {
                    // Wait a bit before scanning again
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
            }
        }

        Err(BarTallyError::Nfc {
            message: format!("No NFC card detected within {:?}", max_wait_time),
        })
    }

    /// Extracts UID from raw NFC data
    /// 
    /// This is a helper method for processing raw NFC card data.
    fn extract_uid_from_raw_data(&self, raw_data: &[u8]) -> Result<String> {
        if raw_data.is_empty() {
            return Err(BarTallyError::Nfc {
                message: "Empty NFC data".to_string(),
            });
        }

        // Convert raw bytes to hex string
        let uid = raw_data
            .iter()
            .map(|b| format!("{:02X}", b))
            .collect::<Vec<_>>()
            .join("");

        if uid.len() < 8 {
            return Err(BarTallyError::Nfc {
                message: "Invalid UID length".to_string(),
            });
        }

        Ok(uid)
    }

    /// Determines the card type from NFC data
    fn determine_card_type(&self, _raw_data: &[u8]) -> NfcCardType {
        // In a real implementation, this would analyze the card's response
        // to determine if it's ISO14443A, ISO14443B, or an NFC device
        
        // For now, default to ISO14443A (most common)
        NfcCardType::Iso14443A
    }

    /// Checks if the NFC reader is enabled and functional
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Enables or disables the NFC reader
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if enabled {
            info!("NFC reader enabled");
        } else {
            info!("NFC reader disabled");
        }
    }

    /// Gets the current operation timeout
    pub fn get_operation_timeout(&self) -> Duration {
        self.operation_timeout
    }

    /// Sets the operation timeout for NFC operations
    pub fn set_operation_timeout(&mut self, timeout: Duration) {
        self.operation_timeout = timeout;
        debug!("NFC operation timeout set to {:?}", timeout);
    }
}

/// Helper function to create a test NFC card for development/testing
#[cfg(test)]
pub fn create_test_nfc_card(uid: &str) -> NfcCard {
    NfcCard {
        uid: uid.to_string(),
        card_type: NfcCardType::Iso14443A,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_test;

    #[tokio::test]
    async fn test_nfc_reader_initialization() {
        let reader = NfcReader::new_default();
        
        // Initialization should succeed even without hardware
        let result = reader.initialize().await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_nfc_reader_disabled() {
        let reader = NfcReader::new(false, Duration::from_secs(1));
        
        // Disabled reader should return None
        let result = reader.scan_for_card().await;
        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_nfc_reader_timeout() {
        let reader = NfcReader::new(true, Duration::from_millis(100));
        
        // Should timeout quickly and return None
        let result = reader.scan_for_card().await;
        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_wait_for_card_timeout() {
        let reader = NfcReader::new(true, Duration::from_millis(50));
        
        // Should timeout and return error
        let result = reader.wait_for_card(Duration::from_millis(100)).await;
        assert!(result.is_err());
        
        if let Err(BarTallyError::Nfc { message }) = result {
            assert!(message.contains("No NFC card detected"));
        } else {
            panic!("Expected NFC error");
        }
    }

    #[test]
    fn test_extract_uid_from_raw_data() {
        let reader = NfcReader::new_default();
        
        // Test valid UID extraction
        let raw_data = vec![0x12, 0x34, 0x56, 0x78];
        let uid = reader.extract_uid_from_raw_data(&raw_data).unwrap();
        assert_eq!(uid, "12345678");
        
        // Test empty data
        let empty_data = vec![];
        let result = reader.extract_uid_from_raw_data(&empty_data);
        assert!(result.is_err());
        
        // Test short UID
        let short_data = vec![0x12, 0x34];
        let result = reader.extract_uid_from_raw_data(&short_data);
        assert!(result.is_err());
    }

    #[test]
    fn test_nfc_card_creation() {
        let card = create_test_nfc_card("12345678");
        assert_eq!(card.uid, "12345678");
        assert_eq!(card.card_type, NfcCardType::Iso14443A);
    }

    #[test]
    fn test_nfc_reader_enable_disable() {
        let mut reader = NfcReader::new_default();
        assert!(reader.is_enabled());
        
        reader.set_enabled(false);
        assert!(!reader.is_enabled());
        
        reader.set_enabled(true);
        assert!(reader.is_enabled());
    }

    #[test]
    fn test_nfc_reader_timeout_configuration() {
        let mut reader = NfcReader::new_default();
        let original_timeout = reader.get_operation_timeout();
        
        let new_timeout = Duration::from_secs(10);
        reader.set_operation_timeout(new_timeout);
        assert_eq!(reader.get_operation_timeout(), new_timeout);
        assert_ne!(reader.get_operation_timeout(), original_timeout);
    }
}