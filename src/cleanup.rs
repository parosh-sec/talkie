/// Rule-based post-processing without any LLM — instant and zero extra RAM/CPU.
pub fn clean_text(raw: &str, remove_fillers: bool) -> String {
    let collapsed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    if !remove_fillers {
        return trimmed.to_string();
    }

    // Remove standalone filler sounds like "uh", "um" when isolated.
    let words: Vec<&str> = trimmed
        .split(' ')
        .filter(|w| {
            let bare = w
                .trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ':'))
                .to_ascii_lowercase();
            !matches!(bare.as_str(), "uh" | "um" | "umm" | "uhh")
        })
        .collect();

    words.join(" ").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::clean_text;

    #[test]
    fn cleans_whitespace_and_fillers() {
        assert_eq!(clean_text("  hello   um  world  ", true), "hello world");
        assert_eq!(clean_text("uh, I think so.", true), "I think so.");
        assert_eq!(clean_text("hello um world", false), "hello um world");
        assert_eq!(clean_text("   ", true), "");
    }
}
