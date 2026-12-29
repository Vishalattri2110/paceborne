// SPDX-License-Identifier: Apache-2.0
//! The Windows package is the program itself under a name that contains `-setup`. Started under that
//! name it copies itself to the user's own programs, without administrator rights.

#[cfg(windows)]
mod windows;

/// What the program was started for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Task {
    pub install: bool,
    /// Asks nothing and does not open the app.
    pub quiet: bool,
}

/// None when the app should simply open.
pub fn task(program: &str, args: &[String]) -> Option<Task> {
    let has = |name: &str| args.iter().any(|a| a == name);
    let quiet = has("--quiet");
    if has("--uninstall") {
        Some(Task { install: false, quiet })
    } else if has("--install") || (args.iter().all(|a| a == "--quiet") && program.to_lowercase().contains("-setup")) {
        Some(Task { install: true, quiet })
    } else {
        None
    }
}

/// Installs or removes the program when it was started for that. Returns true when it is done.
pub fn handle(version: &str) -> bool {
    #[cfg(windows)]
    {
        let program = std::env::current_exe().unwrap_or_default();
        let name = program.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let args: Vec<String> = std::env::args().skip(1).collect();
        if let Some(task) = task(&name, &args) {
            windows::run(task, &program, version);
            return true;
        }
    }
    let _ = version;
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(program: &str, args: &str) -> Option<Task> {
        task(program, &args.split_whitespace().map(str::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn the_name_decides_and_arguments_win() {
        let yes = |install, quiet| Some(Task { install, quiet });
        assert_eq!(of("Paceborne-0.1.9-windows-x86_64-setup", ""), yes(true, false));
        assert_eq!(of("Paceborne-0.1.9-windows-x86_64-setup (1)", "--quiet"), yes(true, true));
        assert_eq!(of("Paceborne-0.1.9-windows-x86_64-setup", "--sample"), None);
        assert_eq!(of("paceborne", ""), None);
        assert_eq!(of("paceborne", "--uninstall --quiet"), yes(false, true));
    }
}
