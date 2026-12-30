//! Словарь пользователя: подсказки модели и замена искажённых слов на правильное написание.

use serde::{Deserialize, Serialize};

/// Больше фраз модель всё равно не учитывает.
const MAX_HINTS: usize = 64;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Term {
    /// Как писать: «Sentry».
    pub text: String,
    /// Как модель это слышит: «сентри», «в центре».
    pub heard: Vec<String>,
}

/// Фразы, к которым модель будет склоняться при распознавании.
pub fn hints(terms: &[Term]) -> Vec<&str> {
    terms.iter().map(|t| t.text.trim()).filter(|t| !t.is_empty()).take(MAX_HINTS).collect()
}

/// Заменяет услышанные варианты на правильное написание. Сравнение без учёта регистра, только целые
/// слова; знаки препинания вокруг сохраняются. При нескольких совпадениях берётся самое длинное.
pub fn apply(terms: &[Term], text: &str) -> String {
    let mut rules: Vec<(Vec<String>, &str)> = Vec::new();
    for t in terms {
        let target = t.text.trim();
        if target.is_empty() {
            continue;
        }
        for form in t.heard.iter().map(String::as_str).chain([target]) {
            let key: Vec<String> = form.split_whitespace().map(|w| core(w).1.to_lowercase()).collect();
            if !key.is_empty() && key.iter().all(|w| !w.is_empty()) {
                rules.push((key, target));
            }
        }
    }
    if rules.is_empty() {
        return text.to_string();
    }
    rules.sort_by_key(|(key, _)| std::cmp::Reverse(key.len()));

    let words: Vec<&str> = text.split(' ').collect();
    let parts: Vec<(&str, String, &str)> = words
        .iter()
        .map(|w| {
            let (pre, mid, post) = core(w);
            (pre, mid.to_lowercase(), post)
        })
        .collect();

    let mut out: Vec<String> = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        let hit = rules.iter().find(|(key, _)| {
            let n = key.len();
            i + n <= parts.len()
                && (0..n).all(|k| parts[i + k].1 == key[k])
                // знак препинания внутри фразы означает, что это разные слова
                && (0..n - 1).all(|k| parts[i + k].2.is_empty() && parts[i + k + 1].0.is_empty())
        });
        match hit {
            Some((key, target)) => {
                let last = i + key.len() - 1;
                out.push(format!("{}{}{}", parts[i].0, target, parts[last].2));
                i = last + 1;
            }
            None => {
                out.push(words[i].to_string());
                i += 1;
            }
        }
    }
    out.join(" ")
}

/// Слово без окружающих знаков препинания: (до, само слово, после). `+` и `#` остаются: «C++», «C#».
fn core(w: &str) -> (&str, &str, &str) {
    let inner = |c: char| c.is_alphanumeric() || matches!(c, '+' | '#');
    let Some(a) = w.find(inner) else { return (w, "", "") };
    let b = w.rfind(inner).map_or(a, |i| i + w[i..].chars().next().map_or(0, char::len_utf8));
    (&w[..a], &w[a..b], &w[b..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(text: &str, heard: &[&str]) -> Term {
        Term { text: text.into(), heard: heard.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn replaces_whole_words_and_keeps_punctuation() {
        let d = [t("Sentry", &["сентри", "в центре"]), t("API", &["апи"])];
        assert_eq!(apply(&d, "Смотри, Сентри, там апи."), "Смотри, Sentry, там API.");
        assert_eq!(apply(&d, "ошибка в центре"), "ошибка Sentry");
        assert_eq!(apply(&d, "ошибка в центрест"), "ошибка в центрест");
        assert_eq!(apply(&d, "«апи»"), "«API»");
    }

    #[test]
    fn fixes_case_of_the_term_itself() {
        assert_eq!(apply(&[t("TypeScript", &[])], "это typescript."), "это TypeScript.");
    }

    #[test]
    fn longest_match_wins_and_punctuation_breaks_phrases() {
        let d = [t("pull request", &["пул реквест"]), t("pool", &["пул"])];
        assert_eq!(apply(&d, "открой пул реквест"), "открой pull request");
        assert_eq!(apply(&d, "пул, реквест"), "pool, реквест");
    }

    #[test]
    fn symbols_and_empty_terms() {
        assert_eq!(apply(&[t("C++", &["си плюс плюс"])], "пишу на си плюс плюс."), "пишу на C++.");
        assert_eq!(apply(&[t("", &["а"])], "а б"), "а б");
        assert_eq!(apply(&[t("X", &["..."])], "а ... б"), "а ... б");
    }
}
