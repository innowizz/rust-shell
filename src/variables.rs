use std::collections::BTreeMap;

use crate::parser;

/// Return the variable name and raw value if a word is an assignment.
pub fn parse_assignment(word: &str) -> Option<(String, String)> {
    let (name, value) = word.split_once('=')?;

    if !is_valid_name(name) {
        return None;
    }

    Some((name.to_string(), value.to_string()))
}

/// Expand variables in a word while preserving single-quoted text literally.
pub fn expand_word(word: &str, variables: &BTreeMap<String, String>) -> String {
    if parser::is_quoted(word) {
        let value = parser::unquote(word);

        // A single-quoted word does not expand variables.
        if word.starts_with('\'') {
            return value;
        }

        return expand_variables(&value, variables);
    }

    expand_variables(word, variables)
}

fn expand_variables(input: &str, variables: &BTreeMap<String, String>) -> String {
    let mut result = String::new();
    let mut characters = input.chars().peekable();

    while let Some(character) = characters.next() {
        if character != '$' {
            result.push(character);
            continue;
        }

        match characters.peek().copied() {
            // Support braced references such as ${HOME_DIR}.
            Some('{') => {
                characters.next();
                let mut name = String::new();
                let mut closed = false;

                for next in characters.by_ref() {
                    if next == '}' {
                        closed = true;
                        break;
                    }
                    name.push(next);
                }

                if closed && is_valid_name(&name) {
                    append_value(&mut result, &name, variables);
                } else {
                    // Keep malformed references unchanged so they are visible to the user.
                    result.push_str("${");
                    result.push_str(&name);
                    if closed {
                        result.push('}');
                    }
                }
            }

            // Support ordinary references such as $HOME_DIR.
            Some(first) if is_name_start(first) => {
                let mut name = String::new();
                name.push(characters.next().unwrap());

                while let Some(next) = characters.peek().copied() {
                    if !is_name_character(next) {
                        break;
                    }
                    name.push(characters.next().unwrap());
                }

                append_value(&mut result, &name, variables);
            }

            // A dollar sign not followed by a variable name stays literal.
            _ => result.push('$'),
        }
    }

    result
}

fn append_value(
    result: &mut String,
    name: &str,
    variables: &BTreeMap<String, String>,
) {
    // An unset variable expands to an empty string.
    if let Some(value) = variables.get(name) {
        result.push_str(value);
    }
}

fn is_valid_name(name: &str) -> bool {
    let mut characters = name.chars();

    match characters.next() {
        Some(first) if is_name_start(first) => {
            characters.all(is_name_character)
        }
        _ => false,
    }
}

fn is_name_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

fn is_name_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}