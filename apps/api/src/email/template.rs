//! The branded HTML wrapper every email is sent in.
//!
//! Email clients are not browsers: no stylesheet survives Gmail and Outlook
//! reliably, flexbox and CSS variables do not exist there, and remote images are
//! often blocked. So the layout is nested tables with inline styles, the colours
//! are the web app's design tokens written out as hex (`apps/web/app/assets/
//! css/main.css`), and the logo travels inside the message as an inline part
//! referenced by [`LOGO_CID`] rather than being fetched from the site.
//!
//! Every piece of text that reaches the HTML goes through [`escape`]: shop and
//! item names are typed by sellers, and a receipt must not become a way to put
//! markup in a buyer's inbox.

/// The `Content-ID` the inline logo is attached under.
pub const LOGO_CID: &str = "payvand-logo";

/// The logo, small enough to travel in every message (rendered at 40px).
pub const LOGO_PNG: &[u8] = include_bytes!("../../assets/email-logo.png");

// Design tokens, from the web app's theme.
const NAVY: &str = "#060B19"; // blue-950, the logo's background
const CYAN: &str = "#39A1FB"; // blue-400, the logo's cyan stroke
const BLUE: &str = "#3F65E8"; // blue-500, primary
const LINK: &str = "#1F40D1"; // blue-600
const TINT: &str = "#F0F7FF"; // blue-50
const PAGE: &str = "#F1F5F9"; // slate-100
const BORDER: &str = "#E2E8F0"; // slate-200
const HEADING: &str = "#0F172A"; // slate-900
const TEXT: &str = "#334155"; // slate-700
const MUTED: &str = "#64748B"; // slate-500
const FONT: &str =
    "Manrope, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif";
const MONO: &str = "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace";

/// Escapes text for an HTML body or a double-quoted attribute.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// One email's HTML, built block by block and wrapped by [`Layout::finish`].
pub struct Layout {
    preheader: String,
    blocks: String,
    footer: String,
}

impl Layout {
    /// `preheader` is the line inbox lists show beside the subject.
    pub fn new(preheader: &str) -> Self {
        Self {
            preheader: preheader.to_string(),
            blocks: String::new(),
            footer: String::new(),
        }
    }

    pub fn heading(mut self, text: &str) -> Self {
        self.blocks.push_str(&format!(
            "<h1 style=\"margin:0 0 16px;font-family:{FONT};font-size:22px;line-height:30px;font-weight:700;color:{HEADING};\">{}</h1>",
            escape(text)
        ));
        self
    }

    pub fn paragraph(mut self, text: &str) -> Self {
        self.blocks.push_str(&format!(
            "<p style=\"margin:0 0 16px;font-family:{FONT};font-size:15px;line-height:24px;color:{TEXT};\">{}</p>",
            escape(text)
        ));
        self
    }

    /// Small, muted text: what to do if the email was not expected, and the like.
    pub fn note(mut self, text: &str) -> Self {
        self.blocks.push_str(&format!(
            "<p style=\"margin:0 0 12px;font-family:{FONT};font-size:13px;line-height:20px;color:{MUTED};\">{}</p>",
            escape(text)
        ));
        self
    }

    /// The email's one call to action, followed by the bare link for clients
    /// that strip buttons or readers who would rather copy it.
    pub fn button(mut self, label: &str, url: &str) -> Self {
        let href = escape(url);
        self.blocks.push_str(&format!(
            "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"margin:8px 0 24px;\">\
             <tr><td align=\"center\" bgcolor=\"{BLUE}\" style=\"border-radius:10px;background-color:{BLUE};\">\
             <a href=\"{href}\" target=\"_blank\" style=\"display:inline-block;padding:13px 26px;font-family:{FONT};font-size:15px;line-height:20px;font-weight:600;color:#FFFFFF;text-decoration:none;border-radius:10px;\">{}</a>\
             </td></tr></table>\
             <p style=\"margin:0 0 20px;font-family:{FONT};font-size:13px;line-height:20px;color:{MUTED};\">\
             If the button does not work, copy this link into your browser:<br>\
             <a href=\"{href}\" target=\"_blank\" style=\"color:{LINK};text-decoration:underline;word-break:break-all;\">{href}</a></p>",
            escape(label)
        ));
        self
    }

    /// An itemised list with its total: `(label, amount)` per line.
    pub fn items(mut self, lines: &[(String, String)], total_label: &str, total: &str) -> Self {
        let mut rows = String::new();
        for (label, amount) in lines {
            rows.push_str(&format!(
                "<tr>\
                 <td style=\"padding:12px 0;border-bottom:1px solid {BORDER};font-family:{FONT};font-size:15px;line-height:22px;color:{TEXT};\">{}</td>\
                 <td align=\"right\" style=\"padding:12px 0 12px 16px;border-bottom:1px solid {BORDER};font-family:{FONT};font-size:15px;line-height:22px;color:{HEADING};white-space:nowrap;\">{}</td>\
                 </tr>",
                escape(label),
                escape(amount)
            ));
        }
        self.blocks.push_str(&format!(
            "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"margin:0 0 20px;\">{rows}</table>\
             <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" bgcolor=\"{TINT}\" style=\"margin:0 0 24px;background-color:{TINT};border-radius:12px;\">\
             <tr>\
             <td style=\"padding:16px 18px;font-family:{FONT};font-size:15px;line-height:22px;font-weight:600;color:{HEADING};\">{}</td>\
             <td align=\"right\" style=\"padding:16px 18px;font-family:{FONT};font-size:20px;line-height:26px;font-weight:700;color:{BLUE};white-space:nowrap;\">{}</td>\
             </tr></table>",
            escape(total_label),
            escape(total)
        ));
        self
    }

    /// Label/value pairs in small print. A value with a URL becomes a link.
    pub fn details(mut self, pairs: &[(&str, Detail)]) -> Self {
        let mut rows = String::new();
        for (label, value) in pairs {
            let value = match value {
                Detail::Text(text) => format!(
                    "<span style=\"color:{TEXT};\">{}</span>",
                    escape(text)
                ),
                Detail::Code(text) => format!(
                    "<span style=\"font-family:{MONO};font-size:12px;color:{TEXT};word-break:break-all;\">{}</span>",
                    escape(text)
                ),
                Detail::Link(label, url) => format!(
                    "<a href=\"{}\" target=\"_blank\" style=\"color:{LINK};text-decoration:underline;\">{}</a>",
                    escape(url),
                    escape(label)
                ),
            };
            rows.push_str(&format!(
                "<tr>\
                 <td valign=\"top\" style=\"padding:6px 16px 6px 0;font-family:{FONT};font-size:13px;line-height:20px;color:{MUTED};white-space:nowrap;\">{}</td>\
                 <td valign=\"top\" style=\"padding:6px 0;font-family:{FONT};font-size:13px;line-height:20px;\">{value}</td>\
                 </tr>",
                escape(label)
            ));
        }
        self.blocks.push_str(&format!(
            "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"margin:0 0 20px;\">{rows}</table>"
        ));
        self
    }

    /// A thin rule between the message and its small print.
    pub fn divider(mut self) -> Self {
        self.blocks.push_str(&format!(
            "<div style=\"height:1px;line-height:1px;font-size:0;background-color:{BORDER};margin:8px 0 20px;\">&nbsp;</div>"
        ));
        self
    }

    /// Why this person got the email, under the card.
    pub fn footer(mut self, text: &str) -> Self {
        self.footer = escape(text);
        self
    }

    /// The complete document.
    pub fn finish(self) -> String {
        let site = escape(&crate::auth::frontend_base_url());
        let preheader = escape(&self.preheader);
        let blocks = self.blocks;
        let reason = if self.footer.is_empty() {
            String::new()
        } else {
            format!(
                "<p style=\"margin:0 0 8px;font-family:{FONT};font-size:12px;line-height:18px;color:{MUTED};\">{}</p>",
                self.footer
            )
        };
        format!(
            "<!DOCTYPE html>\
<html lang=\"en\" xmlns=\"http://www.w3.org/1999/xhtml\">\
<head>\
<meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<meta name=\"x-apple-disable-message-reformatting\">\
<meta name=\"color-scheme\" content=\"light\">\
<meta name=\"supported-color-schemes\" content=\"light\">\
<title>Payvand</title>\
</head>\
<body style=\"margin:0;padding:0;width:100%;background-color:{PAGE};-webkit-text-size-adjust:100%;\">\
<div style=\"display:none;max-height:0;overflow:hidden;opacity:0;mso-hide:all;\">{preheader}&#8199;&#65279;&#847;&#8199;&#65279;&#847;&#8199;&#65279;&#847;</div>\
<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" bgcolor=\"{PAGE}\" style=\"background-color:{PAGE};\">\
<tr><td align=\"center\" style=\"padding:32px 16px;\">\
<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"max-width:560px;\">\
<tr><td bgcolor=\"{NAVY}\" style=\"background-color:{NAVY};border-radius:16px 16px 0 0;padding:22px 32px;\">\
<a href=\"{site}\" target=\"_blank\" style=\"text-decoration:none;\">\
<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\"><tr>\
<td style=\"padding-right:12px;\"><img src=\"cid:{LOGO_CID}\" width=\"39\" height=\"40\" alt=\"\" style=\"display:block;border:0;outline:none;width:39px;height:40px;\"></td>\
<td style=\"font-family:{FONT};font-size:22px;line-height:28px;font-weight:700;color:#FFFFFF;\"><span style=\"color:{CYAN};\">Pay</span>vand</td>\
</tr></table></a>\
</td></tr>\
<tr><td bgcolor=\"{BLUE}\" style=\"height:4px;line-height:4px;font-size:0;background-color:{BLUE};background-image:linear-gradient(90deg,{CYAN},{BLUE});\">&nbsp;</td></tr>\
<tr><td bgcolor=\"#FFFFFF\" style=\"background-color:#FFFFFF;border:1px solid {BORDER};border-top:0;border-radius:0 0 16px 16px;padding:32px;\">\
{blocks}\
</td></tr>\
<tr><td align=\"center\" style=\"padding:24px 16px 0;\">\
{reason}\
<p style=\"margin:0;font-family:{FONT};font-size:12px;line-height:18px;color:{MUTED};\">\
<a href=\"{site}\" target=\"_blank\" style=\"color:{MUTED};text-decoration:none;font-weight:600;\">Payvand</a> &middot; Payments on Solana, straight from buyer to seller.</p>\
</td></tr>\
</table>\
</td></tr>\
</table>\
</body>\
</html>"
        )
    }
}

/// A value in [`Layout::details`].
pub enum Detail {
    Text(String),
    /// An address or other identifier, set in monospace.
    Code(String),
    /// Link text and its URL.
    Link(String, String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seller_text_cannot_become_markup() {
        let html = Layout::new("<b>pre</b>")
            .heading("<script>alert(1)</script>")
            .items(
                &[("Tea & \"cake\"".to_string(), "1.00 USDC".to_string())],
                "Total",
                "1.00 USDC",
            )
            .finish();
        assert!(!html.contains("<script>"), "{html}");
        assert!(!html.contains("<b>pre</b>"), "{html}");
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("Tea &amp; &quot;cake&quot;"));
    }

    #[test]
    fn the_logo_is_the_inline_part_not_a_remote_image() {
        let html = Layout::new("hi").paragraph("Hello").finish();
        assert!(html.contains(&format!("src=\"cid:{LOGO_CID}\"")));
        assert!(LOGO_PNG.starts_with(b"\x89PNG"));
    }

    #[test]
    fn a_button_keeps_its_link_copyable() {
        let html = Layout::new("")
            .button("Reset", "https://example.com/r?token=a&b=c")
            .finish();
        assert_eq!(
            html.matches("https://example.com/r?token=a&amp;b=c")
                .count(),
            3,
            "the href, the fallback href and the fallback text"
        );
    }
}
