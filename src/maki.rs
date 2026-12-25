//! Reads the session states of maki, as the maki-session-status plugin writes
//! them: one `<pid>.status` file for each maki process, with one character for
//! each live session.
//!
//! <https://github.com/zipadoodlez/maki-session-status>

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The plugin writes each file again every 3 s. A file that is older than this
/// is from a maki process that stopped before it could remove the file.
const STALE_AFTER: Duration = Duration::from_secs(10);

const STATUS_EXTENSION: &str = "status";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Working,
    Idle,
    /// The plugin does not write this code yet. It writes `0` for a session
    /// that waits for input.
    Waiting,
}

impl SessionState {
    fn from_code(code: char) -> Option<Self> {
        match code {
            '1' => Some(Self::Working),
            '0' => Some(Self::Idle),
            '2' => Some(Self::Waiting),
            _ => None,
        }
    }

    /// Berkeley Mono, the font of the bar, has these glyphs.
    fn glyph(self) -> char {
        match self {
            Self::Working => '█',
            Self::Idle => '░',
            Self::Waiting => '!',
        }
    }
}

/// Returns `$XDG_STATE_HOME/maki/statusbar`, or `~/.local/state/maki/statusbar`
/// when `XDG_STATE_HOME` is not set. This is where the plugin writes.
pub fn default_status_dir() -> Option<PathBuf> {
    let state_home = std::env::var_os("XDG_STATE_HOME")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/state")))?;
    Some(state_home.join("maki").join("statusbar"))
}

/// Characters that are not a known code are ignored.
pub fn parse_states(content: &str) -> impl Iterator<Item = SessionState> + '_ {
    content.chars().filter_map(SessionState::from_code)
}

fn is_stale(modified: SystemTime, now: SystemTime) -> bool {
    // A modification time in the future gives an error, and is not stale.
    now.duration_since(modified)
        .is_ok_and(|age| age > STALE_AFTER)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProcessState {
    Running,
    Exited,
}

fn process_state(pid: u32) -> ProcessState {
    if Path::new("/proc").join(pid.to_string()).exists() {
        ProcessState::Running
    } else {
        ProcessState::Exited
    }
}

/// Returns the states of all sessions in `dir`, sorted by pid. A missing
/// directory gives no sessions.
pub fn read_sessions(dir: &Path, now: SystemTime) -> Vec<SessionState> {
    read_sessions_with(dir, now, process_state)
}

/// A file of a process that exited is ignored at once. The age check stays,
/// because the kernel can give the pid of an exited maki to a new process.
fn read_sessions_with(
    dir: &Path,
    now: SystemTime,
    process_state: impl Fn(u32) -> ProcessState,
) -> Vec<SessionState> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut files: Vec<(u32, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == STATUS_EXTENSION))
        .filter_map(|path| {
            let pid = path.file_stem()?.to_str()?.parse().ok()?;
            Some((pid, path))
        })
        .filter(|(pid, _)| process_state(*pid) == ProcessState::Running)
        .filter(|(_, path)| {
            std::fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .is_ok_and(|modified| !is_stale(modified, now))
        })
        .collect();
    files.sort_unstable_by_key(|(pid, _)| *pid);

    files
        .iter()
        // The plugin can remove a file after it was listed.
        .filter_map(|(_, path)| std::fs::read_to_string(path).ok())
        .flat_map(|content| parse_states(&content).collect::<Vec<_>>())
        .collect()
}

/// Returns `[maki █ █ ░]`, or an empty string when no session is live.
pub fn format_sessions(sessions: &[SessionState]) -> String {
    if sessions.is_empty() {
        return String::new();
    }
    // A space between the glyphs makes it easy to count the sessions.
    let glyphs: Vec<String> = sessions
        .iter()
        .map(|state| state.glyph().to_string())
        .collect();
    let glyphs = glyphs.join(" ");
    format!("[maki {glyphs}]")
}

#[cfg(test)]
mod tests {
    use super::*;
    use SessionState::{Idle, Waiting, Working};
    use proptest::prelude::*;
    use std::fs::{File, FileTimes};

    fn always_running(_pid: u32) -> ProcessState {
        ProcessState::Running
    }

    fn write_status(dir: &Path, name: &str, content: &str, modified: SystemTime) {
        let path = dir.join(name);
        std::fs::write(&path, content).unwrap();
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_times(FileTimes::new().set_modified(modified))
            .unwrap();
    }

    #[test]
    fn parse_known_codes() {
        let states: Vec<_> = parse_states("1020").collect();
        assert_eq!(states, [Working, Idle, Waiting, Idle]);
    }

    #[test]
    fn parse_ignores_unknown_characters() {
        let states: Vec<_> = parse_states("1\nx 0").collect();
        assert_eq!(states, [Working, Idle]);
    }

    #[test]
    fn parse_empty() {
        assert_eq!(parse_states("").count(), 0);
    }

    #[test]
    fn stale_after_limit() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
        assert!(!is_stale(now, now));
        assert!(!is_stale(now - STALE_AFTER, now));
        assert!(is_stale(now - STALE_AFTER - Duration::from_secs(1), now));
        assert!(!is_stale(now + Duration::from_secs(5), now));
    }

    #[test]
    fn format_no_sessions() {
        assert_eq!(format_sessions(&[]), "");
    }

    #[test]
    fn format_one_glyph_for_each_session() {
        assert_eq!(format_sessions(&[Working, Idle, Waiting]), "[maki █ ░ !]");
    }

    #[test]
    fn read_missing_dir() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        assert!(read_sessions(&missing, SystemTime::now()).is_empty());
    }

    #[test]
    fn read_sorts_by_pid() {
        let dir = tempfile::tempdir().unwrap();
        let now = SystemTime::now();
        write_status(dir.path(), "200.status", "0", now);
        write_status(dir.path(), "30.status", "11", now);
        assert_eq!(
            read_sessions_with(dir.path(), now, always_running),
            [Working, Working, Idle]
        );
    }

    #[test]
    fn read_skips_stale_and_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let now = SystemTime::now();
        write_status(dir.path(), "1.status", "1", now);
        write_status(dir.path(), "2.status", "1", now - Duration::from_secs(60));
        write_status(dir.path(), "3.tmp", "1", now);
        write_status(dir.path(), "name.status", "1", now);
        assert_eq!(
            read_sessions_with(dir.path(), now, always_running),
            [Working]
        );
    }

    #[test]
    fn read_skips_exited_processes() {
        let dir = tempfile::tempdir().unwrap();
        let now = SystemTime::now();
        write_status(dir.path(), "10.status", "1", now);
        write_status(dir.path(), "11.status", "0", now);
        let only_10_runs = |pid| {
            if pid == 10 {
                ProcessState::Running
            } else {
                ProcessState::Exited
            }
        };
        assert_eq!(read_sessions_with(dir.path(), now, only_10_runs), [Working]);
    }

    #[test]
    fn process_state_of_this_process() {
        assert_eq!(process_state(std::process::id()), ProcessState::Running);
    }

    #[test]
    fn process_state_of_impossible_pid() {
        // Linux limits pids to 2^22, so this pid cannot exist.
        assert_eq!(process_state(u32::MAX), ProcessState::Exited);
    }

    proptest! {
        #[test]
        fn parse_gives_one_state_for_each_code(content in "[012a-z \n]{0,64}") {
            let codes = content.chars().filter(|c| matches!(c, '0' | '1' | '2')).count();
            prop_assert_eq!(parse_states(&content).count(), codes);
        }

        #[test]
        fn format_has_one_glyph_for_each_session(
            sessions in proptest::collection::vec(
                prop_oneof![Just(Working), Just(Idle), Just(Waiting)], 1..32)
        ) {
            let formatted = format_sessions(&sessions);
            let glyphs = formatted
                .strip_prefix("[maki ")
                .and_then(|rest| rest.strip_suffix(']'))
                .unwrap();
            prop_assert_eq!(glyphs.split(' ').count(), sessions.len());
        }
    }
}
