//! Allow-list check for OpenOCD command files.
//!
//! The file is checked before OpenOCD is ever started, and it is the only thing
//! standing between a probe command file and the flash of a real device. So it
//! is an allow list and nothing else: a line passes only if it is exactly one
//! of the forms below, and anything this check does not understand is refused.
//!
//! A line (after trimming spaces, tabs and `\r` from both ends) passes if it is
//!
//! - blank, or a `#` comment (which may hold no `;`, `[`, `\` or control
//!   character);
//! - exactly `source [find target/numicro.cfg]`;
//! - `init`, `halt`, `resume` or `shutdown`, alone on the line;
//! - `adapter driver`, `adapter speed`, `adapter serial` or `adapter usb`,
//!   followed by at least one argument (no other `adapter` form passes);
//! - `transport`, `dump_image`, `mdw` or `echo`, as the first word, alone or
//!   followed by arguments.
//!
//! Words are separated by spaces or tabs. Arguments may use only ASCII letters
//! and digits and `_ - . / : + ,`. That keeps out every character Tcl gives a
//! meaning to (`;` `[` `]` `{` `}` `"` `$` `\` and the rest), so one line is
//! always one command. Matching is case-sensitive. No word on any line may
//! contain `reset` or `srst` in any case: attaching under reset is a separate
//! command file with its own review.

use std::fmt;

/// The one `source` line a command file may hold.
const SOURCE_LINE: &str = "source [find target/numicro.cfg]";

/// Commands that must be the whole line.
const BARE: [&str; 4] = ["init", "halt", "resume", "shutdown"];

/// The `adapter` subcommands allowed, each with at least one argument.
const ADAPTER_SUBCOMMANDS: [&str; 4] = ["driver", "speed", "serial", "usb"];

/// Commands allowed as the first word, with arguments.
const WITH_ARGS: [&str; 4] = ["transport", "dump_image", "mdw", "echo"];

/// Why a command file was refused: the line, its number (from 1) and the reason.
#[derive(Debug, PartialEq, Eq)]
pub struct CfgError {
    pub line_no: usize,
    /// The line as it is in the file. May hold control characters.
    pub line: String,
    pub reason: &'static str,
}

impl fmt::Display for CfgError {
    /// Shows the line quoted and escaped, so that a hostile file cannot send
    /// control sequences to the terminal.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "refused: line {}: {} (line: {:?})",
            self.line_no, self.reason, self.line
        )
    }
}

impl std::error::Error for CfgError {}

impl CfgError {
    /// The process exit code for a refused command file.
    pub fn exit_code(&self) -> i32 {
        2
    }
}

/// Check a whole command file. `Ok` means every line is on the allow list.
/// An empty file passes, and so does one with no `init`.
pub fn check_cfg(text: &str) -> Result<(), CfgError> {
    for (i, raw) in text.split('\n').enumerate() {
        if let Err(reason) = check_line(raw) {
            return Err(CfgError {
                line_no: i + 1,
                line: raw.trim_end_matches('\r').to_string(),
                reason,
            });
        }
    }
    Ok(())
}

/// Separates words. A `\r` is only ever trimmed from the ends of a line.
fn is_sep(c: char) -> bool {
    matches!(c, ' ' | '\t')
}

fn is_trim(c: char) -> bool {
    is_sep(c) || c == '\r'
}

fn is_arg_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | ':' | '+' | ',') || is_sep(c)
}

fn check_line(raw: &str) -> Result<(), &'static str> {
    // ASCII whitespace only: Rust's `trim` also strips Unicode spaces that
    // Tcl treats as part of a word.
    let line = raw.trim_matches(is_trim);
    if line.is_empty() {
        return Ok(());
    }
    if line.starts_with('#') {
        return if line
            .chars()
            .any(|c| matches!(c, ';' | '[' | '\\') || (c.is_control() && c != '\t'))
        {
            Err("a comment may not hold ';', '[', a backslash or a control character")
        } else {
            Ok(())
        };
    }
    if line == SOURCE_LINE {
        return Ok(());
    }
    if let Some(c) = line.chars().find(|&c| !is_arg_char(c)) {
        return Err(match c {
            ';' => "';' is not allowed",
            '[' | ']' => "'[' and ']' are not allowed",
            _ => "character not on the allow list",
        });
    }
    let mut words = line.split(is_sep).filter(|w| !w.is_empty());
    let first = words.next().ok_or("empty command")?;
    if line.split(is_sep).any(|w| {
        let w = w.to_ascii_lowercase();
        w.contains("reset") || w.contains("srst")
    }) {
        return Err("nothing that resets is allowed");
    }
    if BARE.contains(&first) {
        return if words.next().is_none() {
            Ok(())
        } else {
            Err("this command takes no arguments")
        };
    }
    if first == "adapter" {
        return match (words.next(), words.next()) {
            (Some(sub), Some(_)) if ADAPTER_SUBCOMMANDS.contains(&sub) => Ok(()),
            _ => Err("adapter is allowed only as driver, speed, serial or usb, with a value"),
        };
    }
    if WITH_ARGS.contains(&first) {
        return Ok(());
    }
    Err("command not on the allow list")
}
