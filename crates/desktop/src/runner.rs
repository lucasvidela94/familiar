use crate::DesktopError;
use std::process::{Command, Stdio};

#[derive(Default)]
pub(crate) struct CommandOutput {
    pub(crate) stdout: String,
}

pub(crate) trait Runner {
    fn run(&self, program: &str, args: &[String]) -> Result<CommandOutput, DesktopError>;
    fn spawn_detached(&self, program: &str, args: &[String]) -> Result<(), DesktopError>;
}

pub(crate) struct ProcessRunner;

impl Runner for ProcessRunner {
    fn run(&self, program: &str, args: &[String]) -> Result<CommandOutput, DesktopError> {
        let output =
            Command::new(program)
                .args(args)
                .output()
                .map_err(|error| DesktopError::Command {
                    program: program.to_owned(),
                    message: error.to_string(),
                })?;
        if !output.status.success() {
            return Err(DesktopError::Command {
                program: program.to_owned(),
                message: format!(
                    "exit code {:?}: {}",
                    output.status.code(),
                    String::from_utf8_lossy(&output.stderr).trim()
                ),
            });
        }
        Ok(CommandOutput {
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        })
    }

    fn spawn_detached(&self, program: &str, args: &[String]) -> Result<(), DesktopError> {
        Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|error| DesktopError::Command {
                program: program.to_owned(),
                message: error.to_string(),
            })
    }
}
