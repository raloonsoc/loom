use std::io::{self, Write};
use std::process::{Command, Stdio};

const SECURITY_PATH: &str = "/usr/bin/security";

pub(super) struct CommandOutput {
    pub(super) code: Option<i32>,
    pub(super) stdout: Vec<u8>,
}

pub(super) trait CommandRunner: Send + Sync {
    fn run(&self, arguments: &[&str], input: Option<&str>) -> io::Result<CommandOutput>;
}

pub(super) struct SecurityTool;

impl CommandRunner for SecurityTool {
    fn run(&self, arguments: &[&str], input: Option<&str>) -> io::Result<CommandOutput> {
        let mut child = Command::new(SECURITY_PATH)
            .args(arguments)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let written = match (child.stdin.take(), input) {
            (Some(mut stdin), Some(input)) => stdin.write_all(input.as_bytes()),
            _ => Ok(()),
        };
        let output = child.wait_with_output()?;
        written?;

        Ok(CommandOutput {
            code: output.status.code(),
            stdout: output.stdout,
        })
    }
}
