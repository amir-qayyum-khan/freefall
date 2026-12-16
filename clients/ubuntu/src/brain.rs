//! How the window starts the existing Python brain. The API key is an
//! environment value for that process only.

use std::fmt;
use std::path::Path;

/// Planner. Matches the Gemini shortcut in `src/freefall/cli.py`.
pub const PLANNER: &str = "gemini:gemini-3.1-flash-lite";
/// Local yes/no checks, so they do not spend Gemini calls.
pub const DECIDER: &str = "local";
/// Speech-to-text. Used only while Talk is held.
pub const STT: &str = "gemini:gemini-3.5-flash-lite";
pub const HOST: &str = "127.0.0.1";
pub const PORT: u16 = 8765;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelChoice {
    Demo,
    Gemini,
}

/// A `python -m freefall.cli serve` invocation.
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    /// Name/value pairs for the child only. `Debug` prints names, not values.
    pub env: Vec<(String, String)>,
}

impl fmt::Debug for Launch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.env.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Launch")
            .field("program", &self.program)
            .field("args", &self.args)
            .field("env_names", &names)
            .finish()
    }
}

/// Build the serve command.
///
/// Demo never receives a key. Gemini refuses to start without one.
pub fn launch(python: &str, choice: ModelChoice, key: Option<&str>) -> Result<Launch, String> {
    let provider = match choice {
        ModelChoice::Demo => "fake:demo",
        ModelChoice::Gemini => PLANNER,
    };
    let mut args = vec![
        "-m".into(),
        "freefall.cli".into(),
        "serve".into(),
        "--host".into(),
        HOST.into(),
        "--port".into(),
        PORT.to_string(),
        "--provider".into(),
        provider.into(),
        "--decider".into(),
        DECIDER.into(),
    ];
    let mut env = Vec::new();
    if choice == ModelChoice::Gemini {
        let key = key.map(str::trim).filter(|value| !value.is_empty());
        let Some(key) = key else {
            return Err("Paste a Gemini API key, or choose Demo.".into());
        };
        args.extend(["--stt".into(), STT.into()]);
        env.push(("GEMINI_API_KEY".into(), key.to_string()));
        env.push(("FREEFALL_APP_KEYS".into(), "GEMINI_API_KEY".into()));
    }
    Ok(Launch {
        program: python.to_string(),
        args,
        env,
    })
}

/// Prefer the repo virtualenv when it exists.
pub fn python_for(repo: &Path) -> String {
    let venv = repo.join(".venv").join("bin").join("python");
    if venv.is_file() {
        venv.to_string_lossy().into_owned()
    } else {
        "python3".into()
    }
}

/// WebSocket URL the window connects to.
pub fn brain_url() -> String {
    format!("ws://{HOST}:{PORT}/v1/session")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gemini_launch_hides_the_key_and_demo_omits_it() {
        let secret = "super-secret-key";
        let gemini = launch("python3", ModelChoice::Gemini, Some(secret)).unwrap();
        assert!(!format!("{gemini:?}").contains(secret));
        assert!(
            gemini
                .env
                .iter()
                .any(|(name, value)| name == "GEMINI_API_KEY" && value == secret)
        );
        assert!(gemini.args.iter().any(|arg| arg == PLANNER));
        assert!(gemini.args.iter().any(|arg| arg == STT));
        assert!(gemini.args.iter().any(|arg| arg == DECIDER));

        let demo = launch("python3", ModelChoice::Demo, Some(secret)).unwrap();
        assert!(!demo.env.iter().any(|(name, _)| name == "GEMINI_API_KEY"));
        assert!(demo.args.iter().any(|arg| arg == "fake:demo"));
        assert!(!demo.args.iter().any(|arg| arg == "--stt"));
    }

    #[test]
    fn gemini_without_a_key_is_refused() {
        assert!(launch("python3", ModelChoice::Gemini, None).is_err());
        assert!(launch("python3", ModelChoice::Gemini, Some("  ")).is_err());
    }
}
