//! Email service for sending confirmation emails and notifications

use crate::{BarTallyError, Result};
use std::time::Duration;
use tracing::{debug, error, info, warn};

/// Email service for sending confirmation emails and notifications
#[derive(Debug, Clone)]
pub struct EmailService {
    /// Whether email functionality is enabled
    enabled: bool,
    /// SMTP server configuration (placeholder for future implementation)
    smtp_config: SmtpConfig,
}

/// SMTP configuration for email sending
#[derive(Debug, Clone)]
pub struct SmtpConfig {
    pub server: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub from_address: String,
    pub from_name: String,
}

impl Default for SmtpConfig {
    fn default() -> Self {
        Self {
            server: "localhost".to_string(),
            port: 587,
            username: "bar-tally@localhost".to_string(),
            password: "".to_string(),
            from_address: "bar-tally@localhost".to_string(),
            from_name: "Bar Tally System".to_string(),
        }
    }
}

impl EmailService {
    /// Creates a new email service with the given configuration
    pub fn new(enabled: bool, smtp_config: SmtpConfig) -> Self {
        Self {
            enabled,
            smtp_config,
        }
    }

    /// Creates a new email service with default configuration
    pub fn new_default() -> Self {
        Self::new(true, SmtpConfig::default())
    }

    /// Creates a disabled email service for testing
    pub fn new_disabled() -> Self {
        Self::new(false, SmtpConfig::default())
    }

    /// Sends an email confirmation message to the user
    /// 
    /// # Arguments
    /// * `email` - The recipient's email address
    /// * `username` - The user's name for personalization
    /// * `confirmation_token` - The confirmation token to include in the email
    /// * `base_url` - The base URL for the confirmation link
    /// 
    /// # Returns
    /// * `Ok(())` - If the email was sent successfully
    /// * `Err(BarTallyError)` - If there was an error sending the email
    pub async fn send_confirmation_email(
        &self,
        email: &str,
        username: &str,
        confirmation_token: &str,
        base_url: &str,
    ) -> Result<()> {
        if !self.enabled {
            info!("Email service is disabled, skipping confirmation email to {}", email);
            return Ok(());
        }

        debug!("Sending confirmation email to {} for user {}", email, username);

        let confirmation_url = format!("{}/auth/confirm/{}", base_url, confirmation_token);
        
        let subject = "Bar Tally System - Email Confirmation";
        let body = self.create_confirmation_email_body(username, &confirmation_url);

        self.send_email(email, subject, &body).await?;

        info!("Confirmation email sent to {} for user {}", email, username);
        Ok(())
    }

    /// Creates the HTML body for the confirmation email
    fn create_confirmation_email_body(&self, username: &str, confirmation_url: &str) -> String {
        format!(
            r#"
<!DOCTYPE html>
<html>
<head>
    <meta charset="utf-8">
    <title>Bar Tally System - Email Confirmation</title>
    <style>
        body {{ font-family: Arial, sans-serif; margin: 0; padding: 20px; background-color: #f5f5f5; }}
        .container {{ max-width: 600px; margin: 0 auto; background-color: white; padding: 30px; border-radius: 10px; box-shadow: 0 2px 10px rgba(0,0,0,0.1); }}
        .header {{ text-align: center; margin-bottom: 30px; }}
        .logo {{ font-size: 24px; font-weight: bold; color: #2c3e50; margin-bottom: 10px; }}
        .subtitle {{ color: #7f8c8d; font-size: 16px; }}
        .content {{ margin-bottom: 30px; line-height: 1.6; color: #34495e; }}
        .button {{ display: inline-block; background-color: #3498db; color: white; padding: 12px 30px; text-decoration: none; border-radius: 5px; font-weight: bold; margin: 20px 0; }}
        .button:hover {{ background-color: #2980b9; }}
        .footer {{ text-align: center; color: #7f8c8d; font-size: 14px; margin-top: 30px; border-top: 1px solid #ecf0f1; padding-top: 20px; }}
        .warning {{ background-color: #fff3cd; border: 1px solid #ffeaa7; padding: 15px; border-radius: 5px; margin: 20px 0; color: #856404; }}
    </style>
</head>
<body>
    <div class="container">
        <div class="header">
            <div class="logo">🍺 Bar Tally System</div>
            <div class="subtitle">Email Confirmation Required</div>
        </div>
        
        <div class="content">
            <p>Hallo <strong>{}</strong>,</p>
            
            <p>Sie haben sich am Bar Tally System angemeldet und eine E-Mail-Bestätigung angefordert.</p>
            
            <p>Um Ihre Sitzung zu bestätigen und Getränke kaufen zu können, klicken Sie bitte auf den folgenden Link:</p>
            
            <div style="text-align: center;">
                <a href="{}" class="button">E-Mail bestätigen</a>
            </div>
            
            <div class="warning">
                <strong>⚠️ Wichtig:</strong> Dieser Link ist nur 10 Minuten gültig. Nach der Bestätigung können Sie 30 Minuten lang Getränke kaufen.
            </div>
            
            <p>Falls Sie diese E-Mail nicht angefordert haben, können Sie sie einfach ignorieren.</p>
            
            <p>Falls der Button nicht funktioniert, können Sie auch diesen Link kopieren und in Ihren Browser einfügen:</p>
            <p style="word-break: break-all; background-color: #f8f9fa; padding: 10px; border-radius: 3px; font-family: monospace;">{}</p>
        </div>
        
        <div class="footer">
            <p>Diese E-Mail wurde automatisch vom Bar Tally System gesendet.</p>
            <p>Bitte antworten Sie nicht auf diese E-Mail.</p>
        </div>
    </div>
</body>
</html>
            "#,
            username, confirmation_url, confirmation_url
        )
    }

    /// Sends a generic email
    /// 
    /// In a real implementation, this would use an SMTP library to send emails.
    /// For development/testing, this logs the email content.
    async fn send_email(&self, to: &str, subject: &str, body: &str) -> Result<()> {
        if !self.enabled {
            debug!("Email service disabled, would send email to {}: {}", to, subject);
            return Ok(());
        }

        // In a real implementation, this would use an SMTP client like lettre
        // For now, we'll log the email for development/testing
        if cfg!(debug_assertions) {
            info!("=== EMAIL SENT ===");
            info!("To: {}", to);
            info!("Subject: {}", subject);
            info!("Body: {}", body);
            info!("==================");
        }

        // Simulate email sending delay
        tokio::time::sleep(Duration::from_millis(100)).await;

        // In production, this would actually send the email via SMTP
        // For now, we'll always succeed in development
        Ok(())
    }

    /// Checks if the email service is enabled
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Enables or disables the email service
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if enabled {
            info!("Email service enabled");
        } else {
            info!("Email service disabled");
        }
    }

    /// Gets the current SMTP configuration
    pub fn get_smtp_config(&self) -> &SmtpConfig {
        &self.smtp_config
    }

    /// Updates the SMTP configuration
    pub fn set_smtp_config(&mut self, config: SmtpConfig) {
        self.smtp_config = config;
        debug!("SMTP configuration updated");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_test;

    #[tokio::test]
    async fn test_email_service_disabled() {
        let email_service = EmailService::new_disabled();
        assert!(!email_service.is_enabled());

        // Should succeed even when disabled
        let result = email_service
            .send_confirmation_email(
                "test@example.com",
                "Test User",
                "test-token",
                "http://localhost:3000",
            )
            .await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_email_service_enabled() {
        let email_service = EmailService::new_default();
        assert!(email_service.is_enabled());

        // Should succeed in development mode
        let result = email_service
            .send_confirmation_email(
                "test@example.com",
                "Test User",
                "test-token",
                "http://localhost:3000",
            )
            .await;
        assert!(result.is_ok());
    }

    #[test]
    fn test_confirmation_email_body_creation() {
        let email_service = EmailService::new_default();
        let body = email_service.create_confirmation_email_body(
            "Test User",
            "http://localhost:3000/auth/confirm/test-token",
        );

        assert!(body.contains("Test User"));
        assert!(body.contains("http://localhost:3000/auth/confirm/test-token"));
        assert!(body.contains("E-Mail bestätigen"));
        assert!(body.contains("10 Minuten gültig"));
    }

    #[test]
    fn test_smtp_config_default() {
        let config = SmtpConfig::default();
        assert_eq!(config.server, "localhost");
        assert_eq!(config.port, 587);
        assert_eq!(config.from_address, "bar-tally@localhost");
    }

    #[test]
    fn test_email_service_configuration() {
        let mut email_service = EmailService::new_default();
        assert!(email_service.is_enabled());

        email_service.set_enabled(false);
        assert!(!email_service.is_enabled());

        let new_config = SmtpConfig {
            server: "smtp.example.com".to_string(),
            port: 465,
            username: "user@example.com".to_string(),
            password: "password".to_string(),
            from_address: "noreply@example.com".to_string(),
            from_name: "Test System".to_string(),
        };

        email_service.set_smtp_config(new_config.clone());
        assert_eq!(email_service.get_smtp_config().server, "smtp.example.com");
        assert_eq!(email_service.get_smtp_config().port, 465);
    }
}