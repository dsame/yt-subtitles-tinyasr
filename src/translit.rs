use clap::ValueEnum;

/// Script conversion for Serbian (and other Latin/Cyrillic) output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Mode {
    Off,
    Lat,
    Cyr,
}

/// Default for a language code: sr → Cyrillic, hr → Latin, anything else → off.
pub fn default_for(lang: &str) -> Mode {
    let base = lang
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match base.as_str() {
        "sr" => Mode::Cyr,
        "hr" => Mode::Lat,
        _ => Mode::Off,
    }
}

pub fn transliterate(text: &str, mode: Mode) -> String {
    match mode {
        Mode::Off => text.to_string(),
        Mode::Cyr => to_cyrillic(text),
        Mode::Lat => to_latin(text),
    }
}

/// Cyrillic letter → its standard Latin form (Љ → "Lj", etc.).
fn cyr_to_lat(c: char) -> Option<&'static str> {
    Some(match c {
        'А' => "A", 'Б' => "B", 'В' => "V", 'Г' => "G", 'Д' => "D", 'Ђ' => "Đ", 'Е' => "E", 'Ж' => "Ž",
        'З' => "Z", 'И' => "I", '\u{0408}' => "J", 'К' => "K", 'Л' => "L", 'Љ' => "Lj", 'М' => "M", 'Н' => "N",
        'Њ' => "Nj", 'О' => "O", 'П' => "P", 'Р' => "R", 'С' => "S", 'Т' => "T", 'Ћ' => "Ć", 'У' => "U",
        'Ф' => "F", 'Х' => "H", 'Ц' => "C", 'Ч' => "Č", 'Џ' => "Dž", 'Ш' => "Š",
        'а' => "a", 'б' => "b", 'в' => "v", 'г' => "g", 'д' => "d", 'ђ' => "đ", 'е' => "e", 'ж' => "ž",
        'з' => "z", 'и' => "i", '\u{0458}' => "j", 'к' => "k", 'л' => "l", 'љ' => "lj", 'м' => "m", 'н' => "n",
        'њ' => "nj", 'о' => "o", 'п' => "p", 'р' => "r", 'с' => "s", 'т' => "t", 'ћ' => "ć", 'у' => "u",
        'ф' => "f", 'х' => "h", 'ц' => "c", 'ч' => "č", 'џ' => "dž", 'ш' => "š",
        _ => return None,
    })
}

/// A Latin letter or digraph → Cyrillic.
fn latin_to_cyr(s: &str) -> Option<&'static str> {
    Some(match s {
        "A" => "А", "B" => "Б", "C" => "Ц", "Č" => "Ч", "Ć" => "Ћ", "D" => "Д", "Đ" => "Ђ",
        "E" => "Е", "F" => "Ф", "G" => "Г", "H" => "Х", "I" => "И", "J" => "Ј", "K" => "К", "L" => "Л",
        "M" => "М", "N" => "Н", "O" => "О", "P" => "П", "R" => "Р", "S" => "С",
        "Š" => "Ш", "T" => "Т", "U" => "У", "V" => "В", "W" => "В", "Z" => "З", "Ž" => "Ж",
        "a" => "а", "b" => "б", "c" => "ц", "č" => "ч", "ć" => "ћ", "d" => "д", "đ" => "ђ",
        "e" => "е", "f" => "ф", "g" => "г", "h" => "х", "i" => "и", "j" => "ј", "k" => "к", "l" => "л",
        "m" => "м", "n" => "н", "o" => "о", "p" => "п", "r" => "р", "s" => "с",
        "š" => "ш", "t" => "т", "u" => "у", "v" => "в", "w" => "в", "z" => "з", "ž" => "ж",
        "DŽ" | "Dž" => "Џ", "dž" | "dŽ" => "џ",
        "Dj" | "DJ" => "Ђ", "dj" => "ђ",
        "Lj" | "LJ" => "Љ", "lj" => "љ",
        "Nj" | "NJ" => "Њ", "nj" => "њ",
        _ => return None,
    })
}

/// "DŽ" → "Dž", "LJ" → "Lj": first letter upper, the rest lower.
fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
        None => String::new(),
    }
}

fn to_cyrillic(text: &str) -> String {
    // Normalize Cyrillic letters to Latin first, so mixed-script input like "дj" becomes "dj" → "ђ".
    let normalized: Vec<char> = text
        .chars()
        .map(|c| cyr_to_lat(c).map(str::to_string).unwrap_or_else(|| c.to_string()))
        .collect::<String>()
        .chars()
        .collect();

    let mut out = String::new();
    let mut i = 0;
    while i < normalized.len() {
        if i + 1 < normalized.len() {
            let two: String = normalized[i..i + 2].iter().collect();
            if let Some(cyr) = latin_to_cyr(&two).or_else(|| latin_to_cyr(&capitalized(&two))) {
                out.push_str(cyr);
                i += 2;
                continue;
            }
        }
        let one = normalized[i].to_string();
        match latin_to_cyr(&one) {
            Some(cyr) => out.push_str(cyr),
            None => out.push(normalized[i]),
        }
        i += 1;
    }
    out
}

fn to_latin(text: &str) -> String {
    text.chars()
        .map(|c| cyr_to_lat(c).map(str::to_string).unwrap_or_else(|| c.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin_to_cyrillic_digraphs() {
        assert_eq!(transliterate("njima", Mode::Cyr), "њима");
        assert_eq!(transliterate("Nj", Mode::Cyr), "Њ");
        assert_eq!(transliterate("DŽ", Mode::Cyr), "Џ");
        assert_eq!(transliterate("dj", Mode::Cyr), "ђ");
    }

    #[test]
    fn cyrillic_to_latin() {
        assert_eq!(transliterate("Љубав", Mode::Lat), "Ljubav");
        assert_eq!(transliterate("Ђорђе", Mode::Lat), "Đorđe");
    }

    #[test]
    fn default_modes() {
        assert_eq!(default_for("sr"), Mode::Cyr);
        assert_eq!(default_for("hr-HR"), Mode::Lat);
        assert_eq!(default_for("en"), Mode::Off);
    }
}
