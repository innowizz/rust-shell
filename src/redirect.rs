/// Holds the command words after separating any output redirections.
pub struct ParsedCommand<'a> {
    pub words: Vec<&'a str>,
    pub stdout: Option<&'a str>,
    pub stderr: Option<&'a str>,
}

/// Remove `>` and `2>` from the command and remember their target filenames.
pub fn parse<'a>(tokens: &[&'a str]) -> Result<ParsedCommand<'a>, &'static str> {
    let mut words = Vec::new();
    let mut stdout = None;
    let mut stderr = None;
    let mut index = 0;

    while index < tokens.len() {
        match tokens[index] {
            ">" => {
                let path = tokens.get(index + 1).copied()
                    .ok_or("expected a filename after >")?;

                if path == ">" || path == "2>" {
                    return Err("expected a filename after >");
                }

                stdout = Some(path);
                index += 2;
            }
            "2>" => {
                let path = tokens.get(index + 1).copied()
                    .ok_or("expected a filename after 2>")?;

                if path == ">" || path == "2>" {
                    return Err("expected a filename after 2>");
                }

                stderr = Some(path);
                index += 2;
            }
            word => {
                words.push(word);
                index += 1;
            }
        }
    }

    Ok(ParsedCommand {
        words,
        stdout,
        stderr,
    })
}