//! End-to-end tests running the compiled binary

use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// Run cogshell with checksums disabled (to keep expected outputs readable), plus `args`
fn cogshell(dir: &Path, args: &[impl AsRef<OsStr>], stdin: impl AsRef<[u8]>) -> Output {
    let args: Vec<&OsStr> = std::iter::once(OsStr::new("-C"))
        .chain(args.iter().map(AsRef::as_ref))
        .collect();
    cogshell_raw(dir, &args, stdin)
}

/// Run cogshell with exactly `args`
fn cogshell_raw(dir: &Path, args: &[impl AsRef<OsStr>], stdin: impl AsRef<[u8]>) -> Output {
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
        .write_all(stdin.as_ref())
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
         echo \"$X from $(basename \"$COGSH_FILE\")\"\n\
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
         echo \"$X from $(basename \"$COGSH_FILE\")\"\n\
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
    // checksums are on by default
    let out = stdout(&cogshell_raw(dir.path(), &["-"], input));
    assert!(
        out.starts_with("[[[cogsh echo a ]]]\na\n[[[end]]] (sum: "),
        "{out}"
    );

    // idempotent with checksums
    assert_eq!(stdout(&cogshell_raw(dir.path(), &["-"], &out)), out);
    // checksum removed with --no-checksums
    assert_eq!(
        stdout(&cogshell_raw(dir.path(), &["--no-checksums", "-"], &out)),
        "[[[cogsh echo a ]]]\na\n[[[end]]]\n"
    );
    // edited output is detected
    let edited = out.replace("\na\n", "\nb\n");
    let err = stderr(&cogshell_raw(dir.path(), &["-"], &edited));
    assert!(
        err.contains("error: generated output has been edited"),
        "{err}"
    );

    // ...but with --force, it's only a warning, and the output is regenerated
    let o = cogshell_raw(dir.path(), &["-f", "-"], &edited);
    assert_eq!(stdout(&o), out);
    let err = String::from_utf8(o.stderr).unwrap();
    assert!(
        err.contains("warning: generated output has been edited"),
        "{err}"
    );
}

#[test]
fn custom_markers() {
    let dir = tempfile::tempdir().unwrap();
    let o = cogshell(
        dir.path(),
        &["--markers", "{{ }} <<end>>", "-"],
        "{{ echo x }}\n<<end>>\n",
    );
    assert_eq!(stdout(&o), "{{ echo x }}\nx\n<<end>>\n");
    let o = cogshell(
        dir.path(),
        &["-M", "<< >> <end>", "-"],
        "<< echo y >>\n<end>\n",
    );
    assert_eq!(stdout(&o), "<< echo y >>\ny\n<end>\n");
    // markers can't be prefixes of each other
    let o = cogshell(dir.path(), &["-M", "{{ }} {{end}}", "-"], "");
    assert_eq!(o.status.code(), Some(2));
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

/// Build a byte string from parts, for mixing raw (non-UTF-8) bytes with text
fn bytes(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

#[test]
fn non_utf8_content_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    // Latin-1 text throughout, an ASCII comment prefix to strip, and non-UTF-8 output from the block
    let input = bytes(&[
        b"caf\xe9\n# [[[cogsh\n# printf 'na\\xefve\\n'\n# ]]]\nold \xff\n# [[[end]]]\n\xe9t\xe9\n",
    ]);
    let o = cogshell(dir.path(), &["-"], &input);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(
        o.stdout,
        bytes(&[b"caf\xe9\n# [[[cogsh\n# printf 'na\\xefve\\n'\n# ]]]\nna\xefve\n# [[[end]]]\n\xe9t\xe9\n"]),
    );
}

#[test]
fn non_ascii_comment_prefix_not_stripped() {
    let dir = tempfile::tempdir().unwrap();
    // only ASCII prefixes are stripped, so the Latin-1 section sign ("\xa7") reaches bash as part of the command
    let input = b"\xa7 [[[cogsh\n\xa7 echo hi\n\xa7 ]]]\n\xa7 [[[end]]]\n";
    let err = String::from_utf8_lossy(&cogshell(dir.path(), &["-"], input).stderr).into_owned();
    assert!(err.contains("command not found"), "{err}");
    assert!(err.contains("block failed"), "{err}");
}

#[test]
fn non_utf8_markers() {
    use std::os::unix::ffi::OsStrExt;
    let dir = tempfile::tempdir().unwrap();
    let markers = OsStr::from_bytes(b"<\xff >\xff <end\xff>");
    let o = cogshell(
        dir.path(),
        &[OsStr::new("--markers"), markers, OsStr::new("-")],
        b"<\xff echo x >\xff\n<end\xff>\n",
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(o.stdout, b"<\xff echo x >\xff\nx\n<end\xff>\n");
}

#[test]
fn parse_error_snippet_with_non_utf8_content() {
    let dir = tempfile::tempdir().unwrap();
    let err = stderr(&cogshell(
        dir.path(),
        &["-"],
        b"\xff\n[[[cogsh\n[[[end]]]\n",
    ));
    assert!(err.contains("unexpected output end marker"), "{err}");
    // the full snippet is rendered, not just the one-line fallback message
    assert!(err.contains("--> <stdin>:3:1"), "{err}");
    assert!(err.contains("program start marker here"), "{err}");
}

/// Non-UTF-8 filenames can't be created on macOS (APFS rejects them), so these only run on Linux
#[cfg(target_os = "linux")]
#[test]
fn non_utf8_filename_and_extension() {
    use std::os::unix::ffi::OsStrExt;
    let dir = tempfile::tempdir().unwrap();
    let name = OsStr::from_bytes(b"f\xff.t\xfe");
    let path = dir.path().join(name);
    fs::write(
        &path,
        "[[[cogsh\nprintf %s \"$COGSH_FILE\" | od -An -tx1 | tr -d ' \\n'; echo\nprintf %s \"$(basename \"$COGSH_PREV_OUTPUT\")\" | od -An -tx1 | tr -d ' \\n'; echo\n]]]\n[[[end]]]\n",
    )
    .unwrap();
    stdout(&cogshell(dir.path(), &[name], ""));
    let out = fs::read_to_string(&path).unwrap();
    // "f\xff.t\xfe"
    assert!(out.contains("\n66ff2e74fe\n"), "{out}");
    // "output_prev_1.t\xfe"
    assert!(
        out.contains("\n6f75747075745f707265765f312e74fe\n"),
        "{out}"
    );
}

#[test]
fn check_reports_changes_without_writing() {
    let dir = tempfile::tempdir().unwrap();
    let stale = "[[[cogsh echo new; touch ran ]]]\nold\n[[[end]]]\n";
    let fresh = "[[[cogsh echo same ]]]\nsame\n[[[end]]]\n";
    fs::write(dir.path().join("stale.txt"), stale).unwrap();
    fs::write(dir.path().join("fresh.txt"), fresh).unwrap();

    // up to date: success, no output
    let o = cogshell(dir.path(), &["--check", "-l", "fresh.txt"], "");
    assert_eq!(stdout(&o), "");
    assert_eq!(String::from_utf8_lossy(&o.stderr), "");

    // stale file anywhere in the list: all files checked, exit 5, nothing written
    let o = cogshell(
        dir.path(),
        &["--check", "--list-changed", "stale.txt", "fresh.txt", "-"],
        stale,
    );
    assert_eq!(o.status.code(), Some(5));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "stale.txt\n<stdin>\n");
    assert_eq!(String::from_utf8_lossy(&o.stderr), "");
    assert_eq!(
        fs::read_to_string(dir.path().join("stale.txt")).unwrap(),
        stale
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("fresh.txt")).unwrap(),
        fresh
    );
    // blocks still ran
    assert!(dir.path().join("ran").exists());

    // errors still take precedence (exit 1)
    let o = cogshell(
        dir.path(),
        &["--check", "-"],
        "[[[cogsh exit 3 ]]]\n[[[end]]]\n",
    );
    assert_eq!(o.status.code(), Some(1));
}

#[test]
fn check_diff() {
    let dir = tempfile::tempdir().unwrap();
    let stale = "[[[cogsh echo new ]]]\nold\n[[[end]]]\n";
    fs::write(dir.path().join("stale.txt"), stale).unwrap();

    // default: git diff --no-index
    let o = cogshell(dir.path(), &["--check", "--diff", "stale.txt"], "");
    assert_eq!(o.status.code(), Some(5));
    let out = String::from_utf8(o.stdout).unwrap();
    assert!(out.contains("\n-old\n+new\n"), "{out}");

    // custom diff command
    for source in ["stale.txt", "-"] {
        // a command with args, given the current and new file paths
        let o = cogshell(dir.path(), &["--check", "--diff=cat -u", source], stale);
        assert_eq!(o.status.code(), Some(5));
        assert_eq!(
            String::from_utf8(o.stdout).unwrap(),
            format!("{stale}[[[cogsh echo new ]]]\nnew\n[[[end]]]\n")
        );
    }
}

#[test]
fn check_diff_command_with_args_and_spaced_path() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("a b.txt"),
        "[[[cogsh echo new ]]]\nold\n[[[end]]]\n",
    )
    .unwrap();
    let o = cogshell(dir.path(), &["--check", "--diff=diff -U0", "a b.txt"], "");
    assert_eq!(o.status.code(), Some(5));
    let out = String::from_utf8(o.stdout).unwrap();
    // GNU diff quotes filenames containing spaces; BSD diff doesn't
    assert!(
        out.contains("--- ./a b.txt") || out.contains("--- \"./a b.txt\""),
        "{out}"
    );
    assert!(out.contains("@@ -2 +2 @@\n-old\n+new\n"), "{out}");

    // a failing diff command is an error
    let o = cogshell(dir.path(), &["--check", "--diff=exit 2;", "a b.txt"], "");
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8(o.stderr).unwrap();
    assert!(err.contains(r#"diff command "exit 2;" failed"#), "{err}");
}

#[test]
fn check_diff_dash_filename() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("-x.txt"),
        "[[[cogsh echo new ]]]\nold\n[[[end]]]\n",
    )
    .unwrap();
    let o = cogshell(dir.path(), &["--check", "--diff", "--", "-x.txt"], "");
    assert_eq!(
        o.status.code(),
        Some(5),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let out = String::from_utf8(o.stdout).unwrap();
    assert!(out.contains("\n-old\n+new\n"), "{out}");

    // also safe for custom diff commands without "--"
    let o = cogshell(
        dir.path(),
        &["--check", "--diff=diff -u", "--", "-x.txt"],
        "",
    );
    assert_eq!(
        o.status.code(),
        Some(5),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let out = String::from_utf8(o.stdout).unwrap();
    assert!(out.contains("\n-old\n+new\n"), "{out}");
}

#[test]
fn prologue_failure() {
    let dir = tempfile::tempdir().unwrap();
    let input = "[[[cogsh echo hi ]]]\n[[[end]]]\n";
    let err = stderr(&cogshell(dir.path(), &["-p", "exit 3", "-"], input));
    assert!(
        err.contains("<stdin>: prologue failed (exit status: 3)"),
        "{err}"
    );
    assert!(!err.contains("block"), "{err}");

    let err = stderr(&cogshell(dir.path(), &["-p", "exit 0", "-"], input));
    assert!(err.contains("<stdin>: prologue exited early"), "{err}");
}

#[test]
fn strict_mode_applies_to_blocks() {
    let dir = tempfile::tempdir().unwrap();
    for prog in [
        "echo \"$UNSET_VAR\"",
        "false; echo after",
        "false | true; echo after",
    ] {
        let input = format!("[[[cogsh {prog} ]]]\n[[[end]]]\n");
        let err = stderr(&cogshell(dir.path(), &["-"], input));
        assert!(err.contains("block failed"), "{prog}: {err}");
    }
}

#[test]
fn block_env_vars() {
    let dir = tempfile::tempdir().unwrap();
    let prog = concat!(
        "echo \"idx=$COGSH_PROG_IDX start=$COGSH_PROG_START ",
        "prev=$COGSH_PREV_OUTPUT_START-$COGSH_PREV_OUTPUT_END file=$COGSH_FILE $0\"; ",
        "cat \"$COGSH_PREV_OUTPUT\"",
    );
    let input = format!(
        "[[[cogsh {prog} ]]]\nold 1\n[[[end]]]\n\n  [[[cogsh {prog} ]]]\n  old 2a\n   old 2b\n  [[[end]]]\n"
    );
    assert_eq!(
        stdout(&cogshell(dir.path(), &["-"], input)),
        format!(
            "[[[cogsh {prog} ]]]\nidx=1 start=1 prev=2-2 file=<stdin> <stdin>\nold 1\n[[[end]]]\n\n  [[[cogsh {prog} ]]]\n  idx=2 start=5 prev=6-7 file=<stdin> <stdin>\n  old 2a\n   old 2b\n  [[[end]]]\n"
        )
    );

    // empty previous output: END is START - 1
    let prog = "echo $COGSH_PREV_OUTPUT_START-$COGSH_PREV_OUTPUT_END";
    let o = cogshell(
        dir.path(),
        &["-"],
        format!("[[[cogsh {prog} ]]]\n[[[end]]]\n"),
    );
    assert_eq!(stdout(&o), format!("[[[cogsh {prog} ]]]\n2-1\n[[[end]]]\n"));
}

#[test]
fn prev_output_is_dedented() {
    let dir = tempfile::tempdir().unwrap();
    let input = "  [[[cogsh sed 's/^/>/' \"$COGSH_PREV_OUTPUT\" ]]]\n  a\n   b\n\n  [[[end]]]\n";
    assert_eq!(
        stdout(&cogshell(dir.path(), &["-"], input)),
        "  [[[cogsh sed 's/^/>/' \"$COGSH_PREV_OUTPUT\" ]]]\n  >a\n  > b\n  >\n  [[[end]]]\n"
    );
}

#[test]
fn exit_code_and_no_write() {
    let dir = tempfile::tempdir().unwrap();
    let stale = "[[[cogsh echo new ]]]\nold\n[[[end]]]\n";
    let fresh = "[[[cogsh echo new ]]]\nnew\n[[[end]]]\n";
    let path = dir.path().join("f.txt");

    // --exit-code: writes, and exits 5 if changed
    fs::write(&path, stale).unwrap();
    let o = cogshell(dir.path(), &["-e", "f.txt"], "");
    assert_eq!(o.status.code(), Some(5));
    assert_eq!(fs::read_to_string(&path).unwrap(), fresh);
    let o = cogshell(dir.path(), &["--exit-code", "f.txt"], "");
    assert_eq!(o.status.code(), Some(0));

    // --no-write: doesn't write, and exits 0 even if it would change
    fs::write(&path, stale).unwrap();
    for flag in ["-W", "--no-write"] {
        let o = cogshell(dir.path(), &[flag, "f.txt"], "");
        assert_eq!(o.status.code(), Some(0));
        assert_eq!(fs::read_to_string(&path).unwrap(), stale);
    }
    // ...including stdin to stdout
    let o = cogshell(dir.path(), &["-W", "-"], stale);
    assert_eq!(stdout(&o), "");
}

#[test]
fn list_changed_while_writing() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("a.txt"),
        "[[[cogsh echo new ]]]\nold\n[[[end]]]\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("b.txt"),
        "[[[cogsh echo new ]]]\nnew\n[[[end]]]\n",
    )
    .unwrap();
    let o = cogshell(dir.path(), &["-l", "a.txt", "b.txt"], "");
    assert_eq!(stdout(&o), "a.txt\n");
    assert!(
        fs::read_to_string(dir.path().join("a.txt"))
            .unwrap()
            .contains("\nnew\n")
    );

    // not allowed when the output itself goes to stdout
    let o = cogshell(dir.path(), &["-l", "-"], "");
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn diff_while_writing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    fs::write(&path, "[[[cogsh echo new ]]]\nold\n[[[end]]]\n").unwrap();
    let o = cogshell(dir.path(), &["-d", "a.txt"], "");
    let out = stdout(&o);
    assert!(out.contains("\n-old\n+new\n"), "{out}");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "[[[cogsh echo new ]]]\nnew\n[[[end]]]\n"
    );
}

#[test]
fn blocks_run_in_file_directory() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    fs::write(dir.path().join("sub/sibling"), "from sibling\n").unwrap();
    let path = dir.path().join("sub/doc.txt");
    fs::write(&path, "[[[cogsh cat sibling ]]]\n[[[end]]]\n").unwrap();
    stdout(&cogshell(dir.path(), &["sub/doc.txt"], ""));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "[[[cogsh cat sibling ]]]\nfrom sibling\n[[[end]]]\n"
    );
}

#[test]
fn shell_state_not_shared_between_files() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), "[[[cogsh X=1 ]]]\n[[[end]]]\n").unwrap();
    fs::write(
        dir.path().join("b.txt"),
        "[[[cogsh echo \"x=${X:-unset}\" ]]]\n[[[end]]]\n",
    )
    .unwrap();
    stdout(&cogshell(dir.path(), &["a.txt", "b.txt"], ""));
    assert_eq!(
        fs::read_to_string(dir.path().join("b.txt")).unwrap(),
        "[[[cogsh echo \"x=${X:-unset}\" ]]]\nx=unset\n[[[end]]]\n"
    );
}

#[test]
fn in_place_write_preserves_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("script.sh");
    fs::write(&path, "[[[cogsh echo new ]]]\n[[[end]]]\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o751)).unwrap();
    stdout(&cogshell(dir.path(), &["script.sh"], ""));
    assert!(fs::read_to_string(&path).unwrap().contains("\nnew\n"));
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o751
    );
}

#[test]
fn blocks_do_not_consume_stdin() {
    let dir = tempfile::tempdir().unwrap();
    // the document itself comes from stdin; a block reading stdin must get nothing (not hang or eat input)
    let input = "[[[cogsh cat; echo done ]]]\n[[[end]]]\ntail\n";
    assert_eq!(
        stdout(&cogshell(dir.path(), &["-"], input)),
        "[[[cogsh cat; echo done ]]]\ndone\n[[[end]]]\ntail\n"
    );
}

#[test]
fn empty_output_clears_previous() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        stdout(&cogshell(
            dir.path(),
            &["-"],
            "[[[cogsh true ]]]\nold\n[[[end]]]\n"
        )),
        "[[[cogsh true ]]]\n[[[end]]]\n"
    );
}

#[test]
fn missing_file() {
    let dir = tempfile::tempdir().unwrap();
    let o = cogshell(dir.path(), &["nope.txt"], "");
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8(o.stderr).unwrap();
    assert!(err.contains("nope.txt: No such file or directory"), "{err}");
}

#[test]
fn crlf_line_endings() {
    let dir = tempfile::tempdir().unwrap();
    // multi-line program (which bash would reject with CRs left in), output with a blank line, and a suffix
    let input = "# [[[cogsh\r\n# if true; then\r\n#   printf 'a\\n\\nb\\n'\r\n# fi\r\n# ]]]\r\nold\r\n# [[[end]]]\r\n";
    assert_eq!(
        stdout(&cogshell(dir.path(), &["-s", " #", "-"], input)),
        input.replace("old\r\n", "a #\r\n\r\nb #\r\n")
    );

    // LF-only block in an otherwise-CRLF file: LF output
    let input = "x\r\n[[[cogsh echo a ]]]\n[[[end]]]\r\n";
    assert_eq!(
        stdout(&cogshell(dir.path(), &["-"], input)),
        "x\r\n[[[cogsh echo a ]]]\na\n[[[end]]]\r\n"
    );

    // idempotent with checksums
    let input = "[[[cogsh echo a ]]]\r\n[[[end]]]\r\n";
    let out = stdout(&cogshell_raw(dir.path(), &["-"], input));
    assert!(
        out.starts_with("[[[cogsh echo a ]]]\r\na\r\n[[[end]]] (sum: "),
        "{out:?}"
    );
    assert_eq!(stdout(&cogshell_raw(dir.path(), &["-"], &out)), out);
}

const BLOCK: &str = "[[[cogsh echo hi ]]]\nold\n[[[end]]]\n";

#[test]
fn config_root_and_path_layers() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(".cogshell.toml"),
        "prologue = [\"A=root\"]\nsuffix = \" #root\"\n\n\
         [path.\"a.md\"]\nprologue = [\"B=path\"]\nsuffix = \" #path\"\n",
    )
    .unwrap();
    let block = "[[[cogsh echo ${A}${B-} ]]]\nold\n[[[end]]]\n";
    fs::write(dir.path().join("a.md"), block).unwrap();
    fs::write(dir.path().join("b.md"), block).unwrap();

    // `./a.md` matches the `a.md` config; prologues accumulate, other keys override (command line last)
    let o = cogshell(dir.path(), &["./a.md", "b.md", "-p", "A=cli"], "");
    assert_eq!(stdout(&o), "");
    assert_eq!(
        fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "[[[cogsh echo ${A}${B-} ]]]\nclipath #path\n[[[end]]]\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("b.md")).unwrap(),
        "[[[cogsh echo ${A}${B-} ]]]\ncli #root\n[[[end]]]\n"
    );
    let o = cogshell(dir.path(), &["-s", " #cli", "a.md"], "");
    assert_eq!(stdout(&o), "");
    assert!(
        fs::read_to_string(dir.path().join("a.md"))
            .unwrap()
            .contains("rootpath #cli")
    );
}

#[test]
fn config_named_files_and_output() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(".cogshell.toml"),
        "[path.\"in.md\"]\noutput = \"out.md\"\n\n[path.\"other.md\"]\n",
    )
    .unwrap();
    fs::write(dir.path().join("in.md"), BLOCK).unwrap();
    fs::write(dir.path().join("other.md"), BLOCK).unwrap();

    let o = cogshell(dir.path(), &[] as &[&str], "");
    assert_eq!(stdout(&o), "");
    assert_eq!(fs::read_to_string(dir.path().join("in.md")).unwrap(), BLOCK);
    assert_eq!(
        fs::read_to_string(dir.path().join("out.md")).unwrap(),
        "[[[cogsh echo hi ]]]\nhi\n[[[end]]]\n"
    );
    assert!(
        fs::read_to_string(dir.path().join("other.md"))
            .unwrap()
            .contains("\nhi\n")
    );

    // --no-config ignores it all
    let o = cogshell(dir.path(), &["--no-config"], "");
    assert!(stderr(&o).contains("at least one FILE is required"));
}

#[test]
fn config_in_cargo_and_pyproject_sections() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
    fs::write(
        dir.path().join("pyproject.toml"),
        "[tool.cogshell]\nsuffix = \" #py\"\n",
    )
    .unwrap();
    fs::write(dir.path().join("a.md"), BLOCK).unwrap();
    // (a Cargo.toml without a cogshell section is skipped)
    cogshell(dir.path(), &["a.md"], "");
    assert!(
        fs::read_to_string(dir.path().join("a.md"))
            .unwrap()
            .contains("hi #py\n")
    );

    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"x\"\n[package.metadata.cogshell]\nsuffix = \" #cargo\"\n",
    )
    .unwrap();
    fs::write(dir.path().join("a.md"), BLOCK).unwrap();
    cogshell(dir.path(), &["a.md"], "");
    assert!(
        fs::read_to_string(dir.path().join("a.md"))
            .unwrap()
            .contains("hi #cargo\n")
    );
}

#[test]
fn explicit_config_and_errors() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("custom.toml"), "suffix = \" #custom\"\n").unwrap();
    fs::write(dir.path().join("a.md"), BLOCK).unwrap();
    cogshell(dir.path(), &["-c", "custom.toml", "a.md"], "");
    assert!(
        fs::read_to_string(dir.path().join("a.md"))
            .unwrap()
            .contains("hi #custom\n")
    );

    let o = cogshell(dir.path(), &["-c", "missing.toml", "a.md"], "");
    assert!(stderr(&o).contains("missing.toml: not found"));

    fs::write(dir.path().join("bad.toml"), "bogus = 1\n").unwrap();
    let o = cogshell(dir.path(), &["-c", "bad.toml", "a.md"], "");
    assert!(stderr(&o).contains("unknown key `bogus`"));

    fs::write(dir.path().join("bad.toml"), "markers = [\"a\", \"b\"]\n").unwrap();
    let o = cogshell(dir.path(), &["-c", "bad.toml", "a.md"], "");
    assert!(stderr(&o).contains("`markers` must be an array of 3 strings"));
}
