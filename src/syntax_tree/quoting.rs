use std::{iter::Peekable, str::Chars};

fn copy_substitution(chars: &mut Peekable<Chars>, output: &mut String) {
    let mut depth = 0;

    for character in chars.by_ref() {
        output.push(character);
        match character {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            break;
        }
    }
}

/// Removes the quoting of a bash word, leaving expansions untouched.
/// <https://www.gnu.org/software/bash/manual/html_node/Quoting.html>
///
/// Returns `None` when a quote is never closed.
pub fn remove_bash_quotes(word: &str) -> Option<String> {
    let mut output = String::new();
    let mut chars = word.chars().peekable();
    let mut in_double_quotes = false;

    while let Some(character) = chars.next() {
        match character {
            '\'' if !in_double_quotes => loop {
                match chars.next()? {
                    '\'' => break,
                    quoted => output.push(quoted),
                }
            },
            '"' => in_double_quotes = !in_double_quotes,
            '\\' => match chars.next() {
                Some('\n') => {}
                Some(escaped) if in_double_quotes && !matches!(escaped, '$' | '`' | '"' | '\\') => {
                    output.push('\\');
                    output.push(escaped);
                }
                Some(escaped) => output.push(escaped),
                None => output.push('\\'),
            },
            '$' if chars.peek() == Some(&'(') => {
                output.push('$');
                copy_substitution(&mut chars, &mut output);
            }
            _ => output.push(character),
        }
    }

    (!in_double_quotes).then_some(output)
}

/// Removes the quoting of a fish word, leaving expansions untouched.
/// <https://fishshell.com/docs/current/language.html#quotes>
///
/// Returns `None` when a quote is never closed or an escape has no literal form.
pub fn remove_fish_quotes(word: &str) -> Option<String> {
    let mut output = String::new();
    let mut chars = word.chars().peekable();
    let mut open_quote = None;

    while let Some(character) = chars.next() {
        match (character, open_quote) {
            ('\'' | '"', None) => open_quote = Some(character),
            (quote, Some(open)) if quote == open => open_quote = None,
            ('\\', Some(quote)) => match chars.next()? {
                '\n' if quote == '"' => {}
                escaped if escaped == quote || escaped == '\\' => output.push(escaped),
                '$' if quote == '"' => output.push('$'),
                other => output.extend(['\\', other]),
            },
            ('\\', None) => match chars.next()? {
                '\n' => {}
                escaped if escaped.is_ascii_alphanumeric() => return None,
                escaped => output.push(escaped),
            },
            ('$', Some('"')) if chars.peek() == Some(&'(') => {
                output.push('$');
                copy_substitution(&mut chars, &mut output);
            }
            _ => output.push(character),
        }
    }

    open_quote.is_none().then_some(output)
}

/// <https://www.nushell.sh/book/working_with_strings.html>
pub fn quote_for_nushell(text: &str) -> String {
    if !text.contains('\'') {
        format!("'{}'", text)
    } else {
        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_bash_quotes() {
        let cases = [
            ("foo", "foo"),
            ("'foo'", "foo"),
            ("\"foo\"", "foo"),
            (r#""a \$(b) \"c\" \s \\s""#, r#"a $(b) "c" \s \s"#),
            (r#"'a "$(date '+%Y')".png'"#, r#"a "$(date +%Y)".png"#),
            (r#""log --format="%h" HEAD""#, "log --format=%h HEAD"),
            (r#""a $(b "c d") e""#, r#"a $(b "c d") e"#),
        ];

        for (word, expected) in cases {
            assert_eq!(remove_bash_quotes(word).as_deref(), Some(expected));
        }
    }

    #[test]
    fn rejects_unclosed_quotes() {
        assert_eq!(remove_bash_quotes("foo'"), None);
        assert_eq!(remove_bash_quotes("\"foo"), None);
    }

    #[test]
    fn removes_fish_quotes() {
        let cases = [
            (r"'it\'s \\ \n $a'", Some(r"it's \ \n $a")),
            (r#""a \$b \"c\" \'d\'""#, Some(r#"a $b "c" \'d\'"#)),
            (r#""a $(b "c d") e""#, Some(r#"a $(b "c d") e"#)),
            (r"a\ b='c d'", Some("a b=c d")),
            (r"a\n", None),
            ("'a", None),
        ];

        for (word, expected) in cases {
            assert_eq!(remove_fish_quotes(word).as_deref(), expected, "{word}");
        }
    }

    #[test]
    fn quotes_for_nushell() {
        assert_eq!(quote_for_nushell(r#"a "b" \s"#), r#"'a "b" \s'"#);
        assert_eq!(quote_for_nushell(r#"it's "b" \s"#), r#""it's \"b\" \\s""#);
    }
}
