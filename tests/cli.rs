//! End-to-end tests running the compiled binary

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn cogshell(dir: &Path, args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_cogshell"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(o: &Output) -> String {
    assert!(
        o.status.success(),
        "failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn stderr(o: &Output) -> String {
    assert!(!o.status.success(), "unexpectedly succeeded");
    String::from_utf8(o.stderr.clone()).unwrap()
}

#[test]
fn in_place_with_shared_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.md");
    fs::write(
        &path,
        "# Title\n\
         <!--[[[cogsh\n\
         X=hello\n\
         echo \"$X from $(basename \"$COGSH_SOURCE\")\"\n\
         ]]]-->\n\
         stale\n\
         <!--[[[end]]]-->\n\
         \n  - [[[cogsh echo \"$X again\"; printf 'no newline' ]]]\n  - [[[end]]]\ntail\n",
    )
    .unwrap();

    let o = cogshell(dir.path(), &["doc.md"], "");
    assert_eq!(stdout(&o), "");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "# Title\n\
         <!--[[[cogsh\n\
         X=hello\n\
         echo \"$X from $(basename \"$COGSH_SOURCE\")\"\n\
         ]]]-->\n\
         hello from doc.md\n\
         <!--[[[end]]]-->\n\
         \n  - [[[cogsh echo \"$X again\"; printf 'no newline' ]]]\n  hello again\n  no newline\n  - [[[end]]]\ntail\n",
    );
}

#[test]
fn stdin_to_stdout_with_prologue_and_suffix() {
    let dir = tempfile::tempdir().unwrap();
    let input = "// [[[cogsh\n// greet world\n// ]]]\n// [[[end]]]\n";
    let o = cogshell(
        dir.path(),
        &[
            "-p",
            "greet() { echo \"hi $1\"; }",
            "-s",
            " // generated",
            "-",
        ],
        input,
    );
    assert_eq!(
        stdout(&o),
        "// [[[cogsh\n// greet world\n// ]]]\nhi world // generated\n// [[[end]]]\n"
    );
}

#[test]
fn checksums() {
    let dir = tempfile::tempdir().unwrap();
    let input = "[[[cogsh echo a ]]]\n[[[end]]]\n";
    let out = stdout(&cogshell(dir.path(), &["-c", "-"], input));
    assert!(
        out.starts_with("[[[cogsh echo a ]]]\na\n[[[end]]] (sum: "),
        "{out}"
    );

    // idempotent with checksums
    assert_eq!(stdout(&cogshell(dir.path(), &["-c", "-"], &out)), out);
    // checksum removed when not requested
    assert_eq!(
        stdout(&cogshell(dir.path(), &["-"], &out)),
        "[[[cogsh echo a ]]]\na\n[[[end]]]\n"
    );
    // edited output is detected
    let err = stderr(&cogshell(
        dir.path(),
        &["-"],
        &out.replace("\na\n", "\nb\n"),
    ));
    assert!(err.contains("generated output has been edited"), "{err}");
}

#[test]
fn custom_markers() {
    let dir = tempfile::tempdir().unwrap();
    let o = cogshell(
        dir.path(),
        &["--markers", "{{ }} {{end}}", "-"],
        "{{ echo x }}\n{{end}}\n",
    );
    assert_eq!(stdout(&o), "{{ echo x }}\nx\n{{end}}\n");
}

#[test]
fn output_option() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("in.txt"),
        "[[[cogsh echo a ]]]\n[[[end]]]\n",
    )
    .unwrap();
    stdout(&cogshell(dir.path(), &["-o", "out.txt", "in.txt"], ""));
    assert_eq!(
        fs::read_to_string(dir.path().join("in.txt")).unwrap(),
        "[[[cogsh echo a ]]]\n[[[end]]]\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("out.txt")).unwrap(),
        "[[[cogsh echo a ]]]\na\n[[[end]]]\n"
    );
}

#[test]
fn failing_block() {
    let dir = tempfile::tempdir().unwrap();
    let err = stderr(&cogshell(
        dir.path(),
        &["-"],
        "x\n  [[[cogsh false ]]]\n[[[end]]]\n",
    ));
    assert!(err.contains("<stdin>:2:3: block failed"), "{err}");
}

#[test]
fn block_exiting_early() {
    let dir = tempfile::tempdir().unwrap();
    let err = stderr(&cogshell(
        dir.path(),
        &["-"],
        "[[[cogsh exit 0 ]]]\n[[[end]]]\n",
    ));
    assert!(err.contains("block exited early"), "{err}");
}

#[test]
fn parse_error() {
    let dir = tempfile::tempdir().unwrap();
    let err = stderr(&cogshell(dir.path(), &["-"], "[[[cogsh\n[[[end]]]\n"));
    assert!(err.contains("unexpected output end marker"), "{err}");
}

#[test]
fn unchanged_file_not_rewritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plain.txt");
    fs::write(&path, "no blocks\n").unwrap();
    let before = fs::metadata(&path).unwrap().modified().unwrap();
    stdout(&cogshell(dir.path(), &["plain.txt"], ""));
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
}
