//! Helpers that the integration tests share.

use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

/// Git in `dir`, without the variables that point git at a repository (`git rev-parse --local-env-vars`).
/// Git sets `GIT_DIR` for the hooks it runs,
/// so under the pre-push hook these commands would otherwise run on Pargit's own repository.
/// It reads no system or global configuration either.
pub fn git(dir: &Path) -> Command {
    static REPOSITORY_VARIABLES: OnceLock<Vec<String>> = OnceLock::new();
    let variables = REPOSITORY_VARIABLES.get_or_init(|| {
        let output = Command::new("git")
            .args(["rev-parse", "--local-env-vars"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git rev-parse --local-env-vars failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    });
    let mut command = Command::new("git");
    command.current_dir(dir);
    for variable in variables {
        command.env_remove(variable);
    }
    command.env("GIT_CONFIG_NOSYSTEM", "1");
    command.env(
        "GIT_CONFIG_GLOBAL",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
    );
    command
}
