use crate::parser;

/// Parse a line into commands that the shell will run in order.
pub fn parse_commands(input: &str) -> Result<Vec<Vec<String>>, String> {
    parser::parse_line(input)
}