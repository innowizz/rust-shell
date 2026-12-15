use std::{env, fs, path::Path};

/// Expand each input token before it is passed to a built-in or external command.
pub fn expand_tokens(tokens: &[&str]) -> Vec<String> {
    let mut expanded = Vec::new();

    for token in tokens {
        // Expand in this order so a path like ~/Documents is handled before globbing.
        let token = expand_tilde(token);
        let token = expand_dot(&token);

        if token.contains('*') {
            let matches = expand_star(&token);

            if matches.is_empty() {
                // Leave unmatched patterns intact for the command to handle.
                expanded.push(token);
            } else {
                expanded.extend(matches);
            }
        } else {
            expanded.push(token);
        }
    }

    expanded
}

fn expand_tilde(token: &str) -> String {
    // Only expand ~ when it stands for the home directory at the start of a path.
    if token != "~" && !token.starts_with("~/") && !token.starts_with("~\\") {
        return token.to_string();
    }

    // USERPROFILE is used on Windows; HOME is a fallback for other environments.
    let home = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME"));

    match home {
        Some(home) => {
            let rest = &token[1..];
            format!("{}{}", Path::new(&home).display(), rest)
        }
        None => token.to_string(),
    }
}

fn expand_dot(token: &str) -> String {
    // Turn . and paths beginning with ./ or .\ into paths from the current directory.
    if token == "." {
        return env::current_dir()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|_| token.to_string());
    }

    let rest = token
        .strip_prefix("./")
        .or_else(|| token.strip_prefix(".\\"));

    match rest {
        Some(rest) => env::current_dir()
            .map(|path| path.join(rest).display().to_string())
            .unwrap_or_else(|_| token.to_string()),
        None => token.to_string(),
    }
}

fn expand_star(pattern: &str) -> Vec<String> {
    let path = Path::new(pattern);

    // Match * in the filename part, for example *.rs or src/*.rs.
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    let file_pattern = match path.file_name() {
        Some(name) => name.to_string_lossy(),
        None => return Vec::new(),
    };

    // If the directory can't be read, report no matches; the caller keeps the pattern.
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };

    let mut matches = Vec::new();

    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();

        if matches_pattern(&file_pattern, &file_name) {
            matches.push(directory.join(file_name.as_ref()).display().to_string());
        }
    }

    // Sorting makes the expanded results appear in a predictable order.
    matches.sort();
    matches
}

fn matches_pattern(pattern: &str, text: &str) -> bool {
    // Windows file matching is case-insensitive; other platforms are case-sensitive.
    #[cfg(windows)]
    let (pattern, text) = (pattern.to_lowercase(), text.to_lowercase());

    #[cfg(not(windows))]
    let (pattern, text) = (pattern.to_string(), text.to_string());

    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();

    // Dynamic programming: * can match zero or more characters.
    let mut previous = vec![false; text.len() + 1];
    previous[0] = true;

    for character in pattern {
        let mut current = vec![false; text.len() + 1];

        if character == '*' {
            current[0] = previous[0];

            for index in 1..=text.len() {
                current[index] = previous[index] || current[index - 1];
            }
        } else {
            for index in 1..=text.len() {
                current[index] =
                    previous[index - 1] && character == text[index - 1];
            }
        }

        previous = current;
    }

    previous[text.len()]
}