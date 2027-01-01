/// Turkish + English diacritic folding so searches like "sifre", "ogrenme", "yatirim"
/// match "şifre", "öğrenme", "yatırım" cleanly in SQLite FTS5.
pub fn fold_tr_en(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            'ç' | 'Ç' => out.push('c'),
            'ğ' | 'Ğ' => out.push('g'),
            'ı' | 'I' | 'İ' | 'i' => out.push('i'),
            'ö' | 'Ö' => out.push('o'),
            'ş' | 'Ş' => out.push('s'),
            'ü' | 'Ü' => out.push('u'),
            'â' | 'Â' => out.push('a'),
            'î' | 'Î' => out.push('i'),
            'û' | 'Û' => out.push('u'),
            other => {
                for lc in other.to_lowercase() {
                    out.push(lc);
                }
            }
        }
    }
    out
}

/// Conservative token estimator for English + Turkish (~3.5 chars/token).
pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let chars = text.chars().count();
    ((chars as f64) / 3.5).ceil() as usize
}

/// Builds a safe SQLite FTS5 OR-query from arbitrary user input (Turkish & English).
/// Filters common TR/EN stopwords and avoids 2-3 char prefix wildcards (e.g. "ne"* matching "network").
pub fn build_fts_query(raw: &str) -> Option<String> {
    const STOPWORDS: &[&str] = &[
        // Turkish stopwords / question words
        "ne", "mi", "mu", "da", "de", "ve", "bu", "su", "bir", "ben", "benim", "bana", "sen",
        "sana", "senin", "nasil", "hangi", "kim", "kac", "var", "yok", "ile", "icin", "gibi",
        "daha", "cok", "her", "ama", "veya", "ya", "ki", "olan", "olarak", "istiyorum",
        "kullaniyorum", "vermeni", "cevap", "hakkinda", "neler", "nedir", "nerede", "neyle",
        // English stopwords / question words
        "is", "am", "are", "was", "were", "be", "the", "an", "to", "of", "in", "on", "at", "for",
        "with", "what", "how", "who", "where", "when", "which", "my", "me", "do", "does", "did",
        "can", "could", "would", "should", "you", "your", "and", "or", "not", "have", "has",
        "had", "want", "use", "using", "about",
    ];

    let folded = fold_tr_en(raw);
    let raw_tokens: Vec<&str> = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .take(12)
        .collect();
    if raw_tokens.is_empty() {
        return None;
    }

    // Stopword olmayan anlamlı kelimeleri seç; hepsi stopword ise ham listeyi kullanma (vektör aramasına bırak).
    let meaningful: Vec<String> = raw_tokens
        .into_iter()
        .filter(|t| !STOPWORDS.contains(t))
        .map(|t| {
            let clean = t.replace('"', "");
            if clean.chars().count() >= 4 {
                format!("\"{clean}\"*")
            } else {
                format!("\"{clean}\"")
            }
        })
        .collect();

    if meaningful.is_empty() {
        None
    } else {
        Some(meaningful.join(" OR "))
    }
}

/// Normalizes a project name into a safe filesystem/URL slug.
pub fn slugify(input: &str) -> String {
    let folded = fold_tr_en(input);
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in folded.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    slug.trim_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_turkish_characters() {
        assert_eq!(fold_tr_en("İstanbul Öğrenme Çalışma Şekli"), "istanbul ogrenme calisma sekli");
        assert_eq!(slugify("Project-Atlas-Demo"), "project-atlas-demo");
        // "ne" stopword'ü elenmeli, "telefonum" kalmalı
        assert_eq!(build_fts_query("telefonum ne"), Some("\"telefonum\"*".to_string()));
        // 3 harfli anlamlı kelime wildcard olmadan tam eşleşmeli
        assert_eq!(build_fts_query("VPS ne"), Some("\"vps\"".to_string()));
    }
}
