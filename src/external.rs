use std::{
    fs::File,
    process::{Command, Stdio},
};

pub fn run(
    command: &str,
    args: &[&str],
    stdout_path: Option<&str>,
    stderr_path: Option<&str>,
) {
    // Create redirect files before starting the process; File::create truncates existing files.
    let stdout_file = match stdout_path {
        Some(path) => match File::create(path) {
            Ok(file) => Some(file),
            Err(error) => {
                eprintln!("could not redirect stdout to {path}: {error}");
                return;
            }
        },
        None => None,
    };

    let stderr_file = match stderr_path {
        Some(path) => match File::create(path) {
            Ok(file) => Some(file),
            Err(error) => {
                eprintln!("could not redirect stderr to {path}: {error}");
                return;
            }
        },
        None => None,
    };

    let mut process = Command::new(command);
    process.args(args);

    // Without a redirect, the child inherits the shell's terminal output.
    if let Some(file) = stdout_file {
        process.stdout(Stdio::from(file));
    }
    if let Some(file) = stderr_file {
        process.stderr(Stdio::from(file));
    }

    // Wait for the process to finish before displaying the next shell prompt.
    if let Err(error) = process.status() {
        eprintln!("{command}: {error}");
    }
}