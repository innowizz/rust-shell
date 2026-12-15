use pest::Parser;
use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "shell.pest"]
struct ShellParser;

/// Parse one input line into commands, keeping quoted text together.
pub fn parse_line(input: &str) -> Result<Vec<Vec<String>>, String> {
    let parsed = ShellParser::parse(Rule::line, input)
        .map_err(|error| error.to_string())?;

    let Some(line_pair) = parsed.into_iter().next() else {
        return Err("parser returned no input line".to_string());
    };

    let mut commands = Vec::new();

    for command_pair in line_pair.into_inner() {
        if command_pair.as_rule() != Rule::command {
            continue;
        }

        // Keep each token's original quotes until redirections have been identified.
        let words: Vec<String> = command_pair
            .into_inner()
            .filter(|pair| pair.as_rule() == Rule::token)
            .map(|pair| pair.as_str().to_string())
            .collect();

        if !words.is_empty() {
            commands.push(words);
        }
    }

    Ok(commands)
}

/// Check whether a token is surrounded by matching single or double quotes.
pub fn is_quoted(token: &str) -> bool {
    let bytes = token.as_bytes();

    bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
}

/// Remove surrounding quotes and unescape characters inside double quotes.
pub fn unquote(token: &str) -> String {
    if !is_quoted(token) {
        return token.to_string();
    }

    let inner = &token[1..token.len() - 1];

    // Characters inside single quotes stay literal.
    if token.starts_with('\'') {
        return inner.to_string();
    }

    let mut result = String::new();
    let mut characters = inner.chars();

    // In double quotes, a backslash makes the following character literal.
    while let Some(character) = characters.next() {
        if character == '\\' {
            if let Some(escaped) = characters.next() {
                result.push(escaped);
            }
        } else {
            result.push(character);
        }
    }

    result
}