//! Best-effort transactional email.
//!
//! Same shape as the Django setup Beacon uses: with no SMTP configured
//! (local development) the full message is printed to the console — the
//! equivalent of Django's `console.EmailBackend` — and with `EMAIL_HOST`
//! set it is delivered over SMTP. The expected free production setup is
//! Gmail SMTP with an app password (`smtp.gmail.com`, port 587, STARTTLS).
//!
//! Every message carries a plain-text part and a branded HTML part (see
//! [`template`]); clients that cannot show HTML read the text.
//!
//! Sends are blocking (SMTP is blocking); async callers should wrap
//! [`send`] in `spawn_blocking`. Delivery failures are logged, never
//! surfaced to the end user.

pub mod template;

use lettre::message::header::ContentType;
use lettre::message::{Attachment, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};

/// One message, in both of the forms it is sent in.
#[derive(Debug, Clone)]
pub struct Email {
    pub subject: String,
    /// The plain-text part: complete on its own, links written out.
    pub text: String,
    /// The HTML part, built with [`template::Layout`].
    pub html: String,
}

/// The message body: text and HTML as alternatives, the HTML with the logo it
/// references attached inline.
fn body(email: &Email) -> MultiPart {
    let png = ContentType::parse("image/png").expect("a valid content type");
    MultiPart::alternative()
        .singlepart(SinglePart::plain(email.text.clone()))
        .multipart(
            MultiPart::related()
                .singlepart(SinglePart::html(email.html.clone()))
                .singlepart(
                    Attachment::new_inline(template::LOGO_CID.to_string())
                        .body(template::LOGO_PNG.to_vec(), png),
                ),
        )
}

/// The sender address: `DEFAULT_FROM_EMAIL`, falling back to the SMTP
/// username, then to a placeholder so a missing setting never blocks a send.
fn from_address() -> String {
    std::env::var("DEFAULT_FROM_EMAIL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            std::env::var("EMAIL_HOST_USER")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| "no-reply@payvand.local".to_string())
        })
}

/// Sends one email.
///
/// With `EMAIL_HOST` unset the text part — link included — is printed to the
/// console instead, so the reset flow works end to end with zero setup.
pub fn send(to: &str, email: &Email) -> Result<(), String> {
    let subject = email.subject.as_str();
    let from = from_address();

    let host = std::env::var("EMAIL_HOST").unwrap_or_default();
    let host = host.trim().to_string();
    if host.is_empty() {
        eprintln!("[email] EMAIL_HOST not set — printing instead of sending");
        eprintln!("To: {to}");
        eprintln!("From: {from}");
        eprintln!("Subject: {subject}");
        eprintln!("---8<---");
        eprintln!("{}", email.text);
        eprintln!("--->8--- (plus a {}-byte HTML part)", email.html.len());
        return Ok(());
    }

    let port: u16 = std::env::var("EMAIL_PORT")
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(587);
    let username = std::env::var("EMAIL_HOST_USER").unwrap_or_default();
    let password = std::env::var("EMAIL_HOST_PASSWORD").unwrap_or_default();
    // STARTTLS on; `EMAIL_USE_TLS=false` is the escape hatch for servers
    // that genuinely cannot do it.
    let use_tls = std::env::var("EMAIL_USE_TLS")
        .map(|value| value.trim() != "false")
        .unwrap_or(true);

    let message = Message::builder()
        .from(
            from.parse()
                .map_err(|error| format!("bad DEFAULT_FROM_EMAIL: {error}"))?,
        )
        .to(to
            .parse()
            .map_err(|error| format!("bad recipient address: {error}"))?)
        .subject(subject)
        .multipart(body(email))
        .map_err(|error| format!("could not build the message: {error}"))?;

    let mut builder = if !use_tls {
        SmtpTransport::builder_dangerous(&host)
    } else if port == 465 {
        // SMTPS: implicit TLS from the first byte (port 465).
        SmtpTransport::relay(&host).map_err(|error| format!("SMTP setup failed: {error}"))?
    } else {
        // Explicit TLS: connect in plaintext and upgrade with STARTTLS —
        // the submission style Gmail uses on port 587. `relay()` would be
        // wrong here: it speaks SMTPS and dies on the server's plaintext
        // banner.
        SmtpTransport::starttls_relay(&host)
            .map_err(|error| format!("SMTP setup failed: {error}"))?
    };
    builder = builder.port(port);
    if !username.is_empty() {
        builder = builder.credentials(Credentials::new(username, password));
    }

    builder
        .build()
        .send(&message)
        .map_err(|error| format!("SMTP send failed: {error}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_carries_text_html_and_the_inline_logo() {
        let email = Email {
            subject: "Hello".to_string(),
            text: "Plain words".to_string(),
            html: template::Layout::new("pre")
                .paragraph("Rich words")
                .finish(),
        };
        let message = Message::builder()
            .from("a@example.com".parse().unwrap())
            .to("b@example.com".parse().unwrap())
            .subject(&email.subject)
            .multipart(body(&email))
            .unwrap();
        let raw = String::from_utf8_lossy(&message.formatted()).to_string();
        assert!(raw.contains("multipart/alternative"), "{raw}");
        assert!(raw.contains("multipart/related"), "{raw}");
        assert!(raw.contains("text/plain"), "{raw}");
        assert!(raw.contains("text/html"), "{raw}");
        assert!(raw.contains("image/png"), "{raw}");
        assert!(raw.contains(&format!("<{}>", template::LOGO_CID)), "{raw}");
    }
}
