use std::{collections::BTreeMap, env, fs, io::Write, path::Path};

/// Tells the REPL whether a built-in was handled or the shell should exit.
pub enum BuiltinResult {
    Handled,
    Exit,
}

/// Lets the REPL choose built-in output writers or an external process runner.
pub fn is_builtin(command: &str) -> bool {
    matches!(command, "cd" | "ls" | "exit" | "pwd" | "alias")
}

pub fn run(
    command: &str,
    args: &[&str],
    aliases: &mut BTreeMap<String, String>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> BuiltinResult {
    match command {
        "exit" => BuiltinResult::Exit,

        "cd" => {
            match args.first() {
                Some(path) => {
                    // Change the shell process's directory so it persists for later commands.
                    if let Err(error) = env::set_current_dir(Path::new(path)) {
                        let _ = writeln!(stderr, "cd: {error}");
                    }
                }
                None => {
                    let _ = writeln!(stderr, "Usage: cd <directory>");
                }
            }

            BuiltinResult::Handled
        }

        "pwd" => {
            // Print the shell's current working directory.
            match env::current_dir() {
                Ok(path) => {
                    let _ = writeln!(stdout, "{}", path.display());
                }
                Err(error) => {
                    let _ = writeln!(stderr, "pwd: {error}");
                }
            }

            BuiltinResult::Handled
        }

        "ls" => {
            // With no arguments, list the current directory; otherwise process each path.
            let paths: Vec<&str> = if args.is_empty() {
                vec!["."]
            } else {
                args.to_vec()
            };

            for path in paths {
                // Wildcard expansion can produce files as well as directories.
                match fs::metadata(path) {
                    Ok(metadata) if metadata.is_file() => {
                        let name = Path::new(path)
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy();

                        let _ = writeln!(stdout, "{name}");
                    }

                    Ok(metadata) if metadata.is_dir() => match fs::read_dir(path) {
                        Ok(entries) => {
                            for entry in entries {
                                match entry {
                                    Ok(entry) => {
                                        let _ = writeln!(
                                            stdout,
                                            "{}",
                                            entry.file_name().to_string_lossy()
                                        );
                                    }
                                    Err(error) => {
                                        let _ = writeln!(stderr, "ls: {error}");
                                    }
                                }
                            }
                        }
                        Err(error) => {
                            let _ = writeln!(stderr, "ls: {error}");
                        }
                    },

                    Ok(_) => {
                        let _ = writeln!(stdout, "{path}");
                    }
                    Err(error) => {
                        let _ = writeln!(stderr, "ls: {error}");
                    }
                }
            }

            BuiltinResult::Handled
        }

        "alias" => {
            if args.is_empty() {
                // BTreeMap keeps the displayed aliases in alphabetical order.
                for (name, command) in aliases.iter() {
                    let _ = writeln!(stdout, "{name}='{command}'");
                }
            } else if args.len() < 2 {
                let _ = writeln!(stderr, "Usage: alias <name> <command> [arguments...]");
            } else {
                let name = args[0];
                let command = args[1..].join(" ");
                aliases.insert(name.to_string(), command);
            }

            BuiltinResult::Handled
        }

        // The REPL calls this function only for commands identified as built-ins.
        _ => unreachable!("run called with a non-built-in command"),
    }
}