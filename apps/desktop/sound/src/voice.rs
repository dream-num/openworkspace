//! The computer's own voice: a program of the system writes what it says into a file, which is played like any
//! recording. The text goes nowhere else. On Windows and Linux this has not run.

use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering},
    },
};

/// The program that speaks here, where the computer has one.
static SPEAKS: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
    if cfg!(target_os = "macos") {
        Some("/usr/bin/say".into()).filter(|say: &PathBuf| say.exists())
    } else if cfg!(windows) {
        let root = std::env::var_os("SystemRoot")?;
        let shell = r"System32\WindowsPowerShell\v1.0\powershell.exe";
        Some(Path::new(&root).join(shell)).filter(|shell| shell.exists())
    } else {
        let places = std::env::var_os("PATH")?;
        let places: Vec<_> = std::env::split_paths(&places).collect();
        let named = |name: &str| {
            places
                .iter()
                .map(|place| place.join(name))
                .find(|one| one.exists())
        };
        named("espeak-ng").or_else(|| named("espeak"))
    }
});

pub fn is_there() -> bool {
    SPEAKS.is_some()
}

/// The file that is written, which goes with this.
struct Said(PathBuf);
impl Drop for Said {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `text` as a WAV file, in the voice the computer has for this language.
pub fn say(text: &str, language: &str) -> Option<Vec<u8>> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("ows-voice-{}-{next}.wav", std::process::id());
    let said = Said(std::env::temp_dir().join(name));
    let speaks = SPEAKS.as_deref()?;
    let voice = voice_for(language);
    // A voice that the program does not know by this name is left out.
    let spoke = runs(speaks, text, language, voice.as_deref(), &said.0)
        || voice.is_some() && runs(speaks, text, language, None, &said.0);
    std::fs::read(&said.0)
        .ok()
        .filter(|said| spoke && !said.is_empty())
}

fn runs(speaks: &Path, text: &str, language: &str, voice: Option<&str>, to: &Path) -> bool {
    let mut command = Command::new(speaks);
    if cfg!(target_os = "macos") {
        command.args([
            "--file-format=WAVE",
            "--data-format=LEI16@22050",
            "-f",
            "-",
            "-o",
        ]);
        command.arg(to);
        command.args(voice.into_iter().flat_map(|voice| ["-v", voice]));
    } else if cfg!(windows) {
        command.args(["-NoProfile", "-NonInteractive", "-Command", WINDOWS]);
        command
            .env("OWS_VOICE_TO", to)
            .env("OWS_VOICE_LANGUAGE", language);
    } else {
        command.args(["--stdin", "-v", &language.to_ascii_lowercase(), "-w"]);
        command.arg(to);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW
        command.creation_flags(0x0800_0000);
    }
    let quiet = (command.stdin(Stdio::piped()))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut running) = quiet.spawn() else {
        return false;
    };
    // What cannot be written shows in how the program ends.
    if let Some(mut input) = running.stdin.take() {
        let _ = input.write_all(text.as_bytes());
    }
    running.wait().is_ok_and(|ended| ended.success())
}

/// The voice that comes with Windows for desktop programs, in the language that is asked for where it has one.
const WINDOWS: &str = "\
$ErrorActionPreference = 'Stop'; \
Add-Type -AssemblyName System.Speech; \
$text = (New-Object IO.StreamReader([Console]::OpenStandardInput(), [Text.Encoding]::UTF8)).ReadToEnd(); \
$voice = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
$culture = [Globalization.CultureInfo]::GetCultureInfo($env:OWS_VOICE_LANGUAGE); \
try { $voice.SelectVoiceByHints('NotSet', 'NotSet', 0, $culture) } catch { }; \
$voice.SetOutputToWaveFile($env:OWS_VOICE_TO); \
$voice.Speak($text); \
$voice.Dispose()";

/// What the voice is called that the person's system reads this language with.
#[cfg(target_os = "macos")]
fn voice_for(language: &str) -> Option<String> {
    use objc2_avf_audio::AVSpeechSynthesisVoice;
    use objc2_foundation::NSString;
    // SAFETY: both only read what the system knows of its voices, on any thread.
    unsafe {
        let voice = AVSpeechSynthesisVoice::voiceWithLanguage(Some(&NSString::from_str(language)))?;
        Some(voice.name().to_string())
    }
}
#[cfg(not(target_os = "macos"))]
fn voice_for(_: &str) -> Option<String> {
    None
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use crate::devices;

    /// It is written into a file and not played: nothing is heard of this.
    #[test]
    fn the_computer_says_a_text_in_its_language() {
        assert!(devices().has_voice());
        for (language, text) in [
            ("en-US", "The hinge broke twice."),
            (
                "zh-CN",
                "\u{94f0}\u{94fe}\u{574f}\u{4e86}\u{4e24}\u{6b21}\u{3002}",
            ),
        ] {
            let said = devices().say(text, language).expect("a recording");
            assert!(
                said.starts_with(b"RIFF") && said.len() > 20_000,
                "{}",
                said.len()
            );
        }
        let left = std::fs::read_dir(std::env::temp_dir()).unwrap().flatten();
        let own = format!("ows-voice-{}-", std::process::id());
        let mut left = left.filter(|one| one.file_name().to_string_lossy().starts_with(&own));
        assert!(left.next().is_none(), "no file stays");
    }
}
