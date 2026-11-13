use std::process::Command;

pub(crate) fn hide_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    #[cfg(not(windows))]
    let _ = command;
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn hidden_command_keeps_captured_output_and_failure_status() {
        let mut success = Command::new("cmd.exe");
        success.args(["/C", "echo ready"]);
        hide_console(&mut success);
        let output = success.output().unwrap();
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("ready"));

        let mut failure = Command::new("cmd.exe");
        failure.args(["/C", "echo failed 1>&2 & exit /b 7"]);
        hide_console(&mut failure);
        let output = failure.output().unwrap();
        assert_eq!(output.status.code(), Some(7));
        assert!(String::from_utf8_lossy(&output.stderr).contains("failed"));
    }
}
