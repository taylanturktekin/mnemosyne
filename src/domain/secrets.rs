use regex::Regex;
use std::sync::OnceLock;

struct SecretRule {
    label: &'static str,
    regex: Regex,
}

fn secret_rules() -> &'static Vec<SecretRule> {
    static RULES: OnceLock<Vec<SecretRule>> = OnceLock::new();
    RULES.get_or_init(|| {
        vec![
            SecretRule {
                label: "private cryptographic key",
                regex: Regex::new(r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----").unwrap(),
            },
            SecretRule {
                label: "OpenAI/Anthropic/Stripe-style API key",
                regex: Regex::new(r"\b(?:sk-(?:proj-|ant-|live-|test-)?[A-Za-z0-9_\-]{20,})\b").unwrap(),
            },
            SecretRule {
                label: "GitHub personal access token",
                regex: Regex::new(r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}\b").unwrap(),
            },
            SecretRule {
                label: "Google API key",
                regex: Regex::new(r"\bAIza[0-9A-Za-z\-_]{30,}\b").unwrap(),
            },
            SecretRule {
                label: "AWS access key ID",
                regex: Regex::new(r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b").unwrap(),
            },
            SecretRule {
                label: "JWT authentication token",
                regex: Regex::new(r"\beyJ[A-Za-z0-9_\-]{10,}\.eyJ[A-Za-z0-9_\-]{10,}\.[A-Za-z0-9_\-]{10,}\b").unwrap(),
            },
            SecretRule {
                label: "Mnemosyne bearer token",
                regex: Regex::new(r"\bmne_[A-Za-z0-9]{24,}\b").unwrap(),
            },
            SecretRule {
                label: "explicit password or secret assignment",
                regex: Regex::new(r"(?i)\b(?:password|passwd|şifre|parola|api[_\-\s]?key|secret[_\-\s]?key|recovery[_\-\s]?code)\s*[:=]\s*\S{6,}").unwrap(),
            },
        ]
    })
}

/// Checks if text appears to contain secrets/credentials forbidden by Section 11.
pub fn detect_secret(content: &str) -> Option<&'static str> {
    for rule in secret_rules() {
        if rule.regex.is_match(content) {
            return Some(rule.label);
        }
    }
    if contains_luhn_card_number(content) {
        return Some("payment card number");
    }
    None
}

fn contains_luhn_card_number(text: &str) -> bool {
    static CARD_RE: OnceLock<Regex> = OnceLock::new();
    let re = CARD_RE.get_or_init(|| Regex::new(r"\b(?:\d[ \-]?){13,19}\b").unwrap());
    for m in re.find_iter(text) {
        let digits: Vec<u32> = m
            .as_str()
            .chars()
            .filter_map(|c| c.to_digit(10))
            .collect();
        if (13..=19).contains(&digits.len()) && luhn_valid(&digits) {
            // Avoid flagging plain timestamps or all-same digits
            if digits.iter().any(|&d| d != digits[0]) {
                return true;
            }
        }
    }
    false
}

fn luhn_valid(digits: &[u32]) -> bool {
    let mut sum = 0u32;
    let mut double = false;
    for &d in digits.iter().rev() {
        let mut val = d;
        if double {
            val *= 2;
            if val > 9 {
                val -= 9;
            }
        }
        sum += val;
        double = !double;
    }
    sum % 10 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_api_keys_and_passwords() {
        assert!(detect_secret("my key is sk-proj-1234567890abcdefghijklmnop").is_some());
        assert!(detect_secret("password: MySuperSecret123").is_some());
        assert!(detect_secret("şifre: GizliParola99").is_some());
        assert!(detect_secret("-----BEGIN RSA PRIVATE KEY-----\nabc").is_some());
        assert!(detect_secret("Alex uses a Linux workstation with 32 GB RAM.").is_none());
        assert!(detect_secret("Alex kısa açıklamaları tercih eder.").is_none());
    }
}
