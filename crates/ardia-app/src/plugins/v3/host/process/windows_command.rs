use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

const BATCH: &[&str] = &["bat", "cmd"];
const BATCH_PLAIN: &str = r"#$*+-./:?@\_";
const BATCH_PERCENT: &str = "%%cd:~,";

pub struct CommandLine {
    pub application: Vec<u16>,
    pub line: Vec<u16>,
}

pub fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn is_batch(program: &Path) -> bool {
    program
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| BATCH.iter().any(|known| known.eq_ignore_ascii_case(ext)))
}

fn cmd_exe() -> Result<OsString, String> {
    use std::os::windows::ffi::OsStringExt;
    let mut folder = [0u16; 260];
    let len = unsafe { GetSystemDirectoryW(folder.as_mut_ptr(), folder.len() as u32) } as usize;
    if len == 0 || len >= folder.len() {
        return Err("couldn't find the Windows system folder".into());
    }
    let mut path = OsString::from_wide(&folder[..len]);
    path.push("\\cmd.exe");
    Ok(path)
}

pub fn command_line(program: &Path, args: &[String]) -> Result<CommandLine, String> {
    if args.iter().any(|arg| arg.contains('\0')) {
        return Err("an argument can't hold NUL".into());
    }
    if is_batch(program) {
        return Ok(CommandLine {
            application: wide(&cmd_exe()?),
            line: batch_line(&program.to_string_lossy(), args)?
                .encode_utf16()
                .chain([0])
                .collect(),
        });
    }
    let mut line: Vec<u16> = Vec::new();
    line.push(u16::from(b'"'));
    line.extend(program.as_os_str().encode_wide());
    line.push(u16::from(b'"'));
    for arg in args {
        line.extend(format!(" {}", quoted(arg)).encode_utf16());
    }
    line.push(0);
    Ok(CommandLine {
        application: wide(program.as_os_str()),
        line,
    })
}

fn quoted(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"', '\n', '\u{b}']) {
        return arg.to_owned();
    }
    let mut out = String::from("\"");
    let mut slashes = 0;
    for ch in arg.chars() {
        if ch == '"' {
            out.extend(std::iter::repeat_n('\\', slashes + 1));
        }
        slashes = if ch == '\\' { slashes + 1 } else { 0 };
        out.push(ch);
    }
    out.extend(std::iter::repeat_n('\\', slashes));
    out.push('"');
    out
}

fn batch_line(script: &str, args: &[String]) -> Result<String, String> {
    if script.contains('"') || script.ends_with('\\') {
        return Err("that batch file's name can't be launched".into());
    }
    if args.iter().any(|arg| arg.contains(['\r', '\n'])) {
        return Err("a batch file's arguments can't hold line breaks".into());
    }
    let mut line = format!("cmd.exe /e:ON /v:OFF /d /c \"\"{script}\"");
    for arg in args {
        line.push(' ');
        line.push_str(&batch_quoted(arg));
    }
    line.push('"');
    Ok(line)
}

fn batch_quoted(arg: &str) -> String {
    let quote = arg.is_empty()
        || arg.ends_with('\\')
        || arg.chars().any(|ch| {
            (ch.is_ascii() && !ch.is_ascii_alphanumeric() && !BATCH_PLAIN.contains(ch))
                || ('\u{80}'..='\u{9f}').contains(&ch)
        });
    let mut out = String::new();
    if quote {
        out.push('"');
    }
    let mut slashes = 0;
    for ch in arg.chars() {
        match ch {
            '"' => {
                out.extend(std::iter::repeat_n('\\', slashes));
                out.push('"');
            }
            '%' => out.push_str(BATCH_PERCENT),
            _ => {}
        }
        slashes = if ch == '\\' { slashes + 1 } else { 0 };
        out.push(ch);
    }
    if quote {
        out.extend(std::iter::repeat_n('\\', slashes));
        out.push('"');
    }
    out
}

pub fn environment(
    inherited: impl IntoIterator<Item = (OsString, OsString)>,
    added: &[(String, String)],
) -> Vec<u16> {
    let mut merged: BTreeMap<String, (OsString, OsString)> = BTreeMap::new();
    let added = added
        .iter()
        .map(|(key, value)| (OsString::from(key), OsString::from(value)));
    for (key, value) in inherited.into_iter().chain(added) {
        merged.insert(key.to_string_lossy().to_uppercase(), (key, value));
    }
    let mut block: Vec<u16> = Vec::new();
    for (key, value) in merged.values() {
        block.extend(key.encode_wide());
        block.push(u16::from(b'='));
        block.extend(value.encode_wide());
        block.push(0);
    }
    if block.is_empty() {
        block.push(0);
    }
    block.push(0);
    block
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(units: &[u16]) -> String {
        String::from_utf16(units.strip_suffix(&[0]).unwrap()).unwrap()
    }

    fn line(program: &str, args: &[&str]) -> String {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        text(&command_line(Path::new(program), &args).unwrap().line)
    }

    #[test]
    fn arguments_are_quoted_the_way_windows_programs_split_them() {
        assert_eq!(
            line(
                "C:\\a b\\tool.exe",
                &[
                    "plain",
                    "",
                    "two words",
                    "say \"hi\"",
                    "C:\\end dir\\",
                    "C:\\x\\"
                ]
            ),
            r#""C:\a b\tool.exe" plain "" "two words" "say \"hi\"" "C:\end dir\\" C:\x\"#
        );
        assert_eq!(line("t.exe", &["a\\\\\" b"]), r#""t.exe" "a\\\\\" b""#);
    }

    #[test]
    fn a_batch_file_runs_through_cmd_and_its_arguments_cant_add_commands() {
        let built = command_line(
            Path::new("C:\\npm\\codex.cmd"),
            &["a&calc".into(), "%PATH%".into(), "q\"&calc".into()],
        )
        .unwrap();
        assert!(
            text(&built.application)
                .to_lowercase()
                .ends_with("\\system32\\cmd.exe")
        );
        assert_eq!(
            text(&built.line),
            r#"cmd.exe /e:ON /v:OFF /d /c ""C:\npm\codex.cmd" "a&calc" "%%cd:~,%PATH%%cd:~,%" "q""&calc"""#
        );
        assert!(command_line(Path::new("a.bat"), &["x\ny".into()]).is_err());
    }

    #[test]
    fn added_variables_replace_inherited_ones_whatever_their_case() {
        let block = environment(
            [("Path".into(), "C:\\old".into()), ("B".into(), "2".into())],
            &[("PATH".into(), "C:\\new".into()), ("A".into(), "1".into())],
        );
        assert_eq!(
            String::from_utf16(&block).unwrap(),
            "A=1\0B=2\0PATH=C:\\new\0\0"
        );
        assert_eq!(environment([], &[]), [0, 0]);
    }
}
