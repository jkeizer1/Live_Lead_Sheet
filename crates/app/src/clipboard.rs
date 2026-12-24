//! Putting text on the system clipboard, and taking it off. winit has no
//! clipboard, so this runs `xclip`, the standard X11 command line tool, and
//! hands it the text or reads it back.

use std::io::Write;
use std::process::{Command, Stdio};

/// Copies `text` to the clipboard.
///
/// # Errors
///
/// A message in the musician's terms when `xclip` is missing or fails.
pub fn copy(text: &str) -> Result<(), String> {
    let mut child = Command::new("xclip")
        .args(["-selection", "clipboard"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                String::from("Cannot copy: xclip is not installed.")
            } else {
                format!("Cannot copy: xclip did not start ({error}).")
            }
        })?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|error| format!("Cannot copy: xclip did not take the text ({error})."))?;
        // Dropping stdin closes it, which tells xclip the text is complete.
    }
    let status = child
        .wait()
        .map_err(|error| format!("Cannot copy: xclip did not finish ({error})."))?;
    if status.success() {
        Ok(())
    } else {
        Err(String::from("Cannot copy: xclip failed."))
    }
}

/// The text on the clipboard, for a paste into a typed field.
///
/// # Errors
///
/// A message in the musician's terms when `xclip` is missing, fails, or
/// the clipboard holds no text.
pub fn paste() -> Result<String, String> {
    let output = Command::new("xclip")
        .args(["-selection", "clipboard", "-o"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                String::from("Cannot paste: xclip is not installed.")
            } else {
                format!("Cannot paste: xclip did not start ({error}).")
            }
        })?;
    if !output.status.success() {
        return Err(String::from(
            "Cannot paste: the clipboard holds no text. Copy some text first.",
        ));
    }
    String::from_utf8(output.stdout)
        .map_err(|_| String::from("Cannot paste: the clipboard does not hold plain text."))
}
