mod builtins;
mod chain;
mod expand;
mod external;
mod parser;
mod redirect;
mod variables;

use rustyline::completion::{Completer, FilenameCompleter, Pair};
use rustyline::error::ReadlineError;
use rustyline::highlight::{CmdKind, Highlighter};
use rustyline::hint::Hinter;
use rustyline::validate::Validator;
use rustyline::{Context, Editor, Helper};
use std::collections::BTreeMap;
use std::env;
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

// Provides filename and folder-name suggestions when Tab is pressed.
struct ShellHelper {
    filename_completer: FilenameCompleter,
}

impl ShellHelper {
    fn new() -> Self {
        Self {
            filename_completer: FilenameCompleter::new(),
        }
    }
}

// Ask rustyline's filename completer to suggest matches for the text being entered.
impl Completer for ShellHelper {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        ctx: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        self.filename_completer.complete(line, pos, ctx)
    }
}

impl Hinter for ShellHelper {
    type Hint = String;
}

impl Highlighter for ShellHelper {
    fn highlight<'l>(&self, line: &'l str, _pos: usize) -> std::borrow::Cow<'l, str> {
        use std::borrow::Cow;

        // Color built-in command names green and leave other input unchanged.
        let first_word = line.split_whitespace().next();

        match first_word {
            Some("cd" | "ls" | "exit" | "pwd" | "alias") => {
                Cow::Owned(format!("\x1b[32m{line}\x1b[0m"))
            }
            _ => Cow::Borrowed(line),
        }
    }

    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(
        &'s self,
        prompt: &'p str,
        _default: bool,
    ) -> std::borrow::Cow<'b, str> {
        // Color the shell prompt blue.
        std::borrow::Cow::Owned(format!("\x1b[34m{prompt}\x1b[0m"))
    }

    // Ask rustyline to reapply highlighting as the input line changes.
    fn highlight_char(&self, _line: &str, _pos: usize, _kind: CmdKind) -> bool {
        true
    }
}

// These traits complete the helper interface required by rustyline.
impl Validator for ShellHelper {}
impl Helper for ShellHelper {}

// Expand aliases at the start of a command while preserving parsed arguments.
fn expand_alias(
    mut words: Vec<String>,
    aliases: &BTreeMap<String, String>,
) -> Vec<String> {
    // Limit expansion so circular aliases cannot loop forever.
    for _ in 0..16 {
        let Some(raw_command) = words.first() else {
            break;
        };

        let command = parser::unquote(raw_command);
        let Some(replacement) = aliases.get(&command) else {
            break;
        };

        // Parse the alias value so quoted arguments in it stay together.
        let mut replacement_commands = match parser::parse_line(replacement) {
            Ok(commands) => commands,
            Err(_) => break,
        };

        let Some(mut replacement_words) = replacement_commands.drain(..).next() else {
            break;
        };

        replacement_words.extend(words.into_iter().skip(1));
        words = replacement_words;
    }

    words
}

// Expand variables and paths in a redirect target; it must resolve to one file.
fn expand_redirect_path(
    raw_path: Option<&str>,
    variables: &BTreeMap<String, String>,
) -> Result<Option<String>, String> {
    let Some(raw_path) = raw_path else {
        return Ok(None);
    };

    let value = variables::expand_word(raw_path, variables);

    // Quoted redirect paths remain a single literal path.
    if parser::is_quoted(raw_path) {
        return Ok(Some(value));
    }

    let matches = expand::expand_tokens(&[value.as_str()]);

    if matches.len() != 1 {
        return Err(format!(
            "redirect path must resolve to one file: {raw_path}"
        ));
    }

    Ok(matches.into_iter().next())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut editor = Editor::<ShellHelper, rustyline::history::DefaultHistory>::new()?;
    editor.set_helper(Some(ShellHelper::new()));

    // Keep aliases and variables available throughout this shell session.
    let mut aliases = BTreeMap::new();
    let mut variables = BTreeMap::new();

    // Keep reading command lines until the user enters `exit` or closes input.
    'shell: loop {
        let current_dir =
            env::current_dir().unwrap_or_else(|_| Path::new(".").to_path_buf());
        let prompt = format!("{} > ", current_dir.display());

        let input = match editor.readline(&prompt) {
            Ok(input) => input,
            Err(ReadlineError::Interrupted) => {
                // Ctrl+C cancels the current input and returns to a fresh prompt.
                println!("Use `exit` to leave the shell.");
                continue;
            }
            Err(ReadlineError::Eof) => break,
            Err(error) => {
                eprintln!("Could not read input: {error}");
                continue;
            }
        };

        // Save non-empty command lines so they can be recalled with the arrow keys.
        if !input.trim().is_empty() {
            editor.add_history_entry(input.as_str())?;
        }

        // Pest parses the line into commands and keeps quoted text together.
        let commands = match chain::parse_commands(&input) {
            Ok(commands) => commands,
            Err(error) => {
                eprintln!("parse error: {error}");
                continue;
            }
        };

        for raw_words in commands {
            // Expand an alias before checking for assignment or processing arguments.
            let raw_words = expand_alias(raw_words, &aliases);

            // A command containing only NAME=value sets a shell variable.
            if raw_words.len() == 1 {
                if let Some((name, raw_value)) =
                    variables::parse_assignment(&raw_words[0])
                {
                    let value = variables::expand_word(&raw_value, &variables);
                    variables.insert(name, value);
                    continue;
                }
            }

            let parts: Vec<&str> = raw_words.iter().map(String::as_str).collect();

            let parsed = match redirect::parse(&parts) {
                Ok(parsed) => parsed,
                Err(message) => {
                    eprintln!("redirection: {message}");
                    continue;
                }
            };

            let stdout_path = match expand_redirect_path(parsed.stdout, &variables) {
                Ok(path) => path,
                Err(error) => {
                    eprintln!("redirection: {error}");
                    continue;
                }
            };

            let stderr_path = match expand_redirect_path(parsed.stderr, &variables) {
                Ok(path) => path,
                Err(error) => {
                    eprintln!("redirection: {error}");
                    continue;
                }
            };

            // Expand variables first, then paths only for unquoted words.
            let mut command_words = Vec::new();

            for &word in &parsed.words {
                let value = variables::expand_word(word, &variables);

                if parser::is_quoted(word) {
                    // Keep a quoted expansion as one argument and prevent wildcard expansion.
                    command_words.push(value);
                } else {
                    command_words.extend(expand::expand_tokens(&[value.as_str()]));
                }
            }

            let Some(command) = command_words.first().map(String::as_str) else {
                continue;
            };
            let args: Vec<&str> = command_words
                .iter()
                .skip(1)
                .map(String::as_str)
                .collect();

            if builtins::is_builtin(command) {
                // Built-ins write through these handles so their output can be redirected.
                let mut stdout: Box<dyn Write> = match stdout_path.as_deref() {
                    Some(path) => match File::create(path) {
                        Ok(file) => Box::new(file),
                        Err(error) => {
                            eprintln!("could not redirect stdout to {path}: {error}");
                            continue;
                        }
                    },
                    None => Box::new(io::stdout()),
                };

                let mut stderr: Box<dyn Write> = match stderr_path.as_deref() {
                    Some(path) => match File::create(path) {
                        Ok(file) => Box::new(file),
                        Err(error) => {
                            eprintln!("could not redirect stderr to {path}: {error}");
                            continue;
                        }
                    },
                    None => Box::new(io::stderr()),
                };

                match builtins::run(
                    command,
                    &args,
                    &mut aliases,
                    stdout.as_mut(),
                    stderr.as_mut(),
                ) {
                    // Exit immediately instead of running remaining commands.
                    builtins::BuiltinResult::Exit => break 'shell,
                    builtins::BuiltinResult::Handled => {}
                }
            } else {
                // External programs receive redirected streams through their process settings.
                external::run(
                    command,
                    &args,
                    stdout_path.as_deref(),
                    stderr_path.as_deref(),
                );
            }
        }
    }

    Ok(())
}