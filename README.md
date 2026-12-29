# CogShell: Generate parts of files with shell scripts

Embed generated content inside other files using shell scripts.

Directly inspired by [@nedbat](https://github.com/nedbat)'s [`cog`](https://github.com/nedbat/cog), but rewritten from the ground up to focus on Bash instead of Python.

### LLM Disclosure

The idea for this tool, its architecture, and the initial draft of its implementation were fully human-written. LLM assistance has since been used to finish off implementation, fix bugs, and refactor elements of it. Its design and direction are fully human-owned though, and all code going into this tool is either written or reviewed by me.

## Usage

<!--{{{cogsh
echo '```'
HERE="$COGSH_FILE"
THERE=src/args/help.txt
if test "$HERE" -nt "$THERE"; then
  echo "$HERE newer; syncing back to $THERE" >&2
  cat "$COGSH_PREV_OUTPUT" | tail -n+2 | head -n-1 | tee "$THERE"
else
  echo "$THERE newer; syncing back to $HERE" >&2
  cat src/args/help.txt
fi
echo '```'
}}}-->
```
CogShell: Generate parts of files with shell scripts

Usage: cogshell [OPTIONS] FILE...

Runs cogshell Bash code blocks embedded in each FILE, and replaces the previous output
of each block with the new output. Each FILE is modified atomically in place; "-" reads
from stdin and writes to stdout.

Arguments:
  FILE...                  Files to process ("-" for stdin)

Options:
  -h, --help               Print help
  -V, --version            Print version
  -c, --config CFGPATH     Read configuration from CFGPATH
      --no-config          Do not search for cogshell config in files. Cannot be
                           passed with --config.
  -o, --output OUTNAME     Write output to OUTNAME ("-" for stdout) instead of
                           modifying FILE in place. Requires a single input FILE.
  -p, --prologue CODE      Line(s) of code to run once per file before the first
                           block (e.g. "source helpers.sh"). May be repeated.
  -s, --suffix SUFFIX      Append SUFFIX to each non-blank line of output
  -M, --markers MARKERS    The program start, program end, and output end markers,
                           separated by spaces. Markers may not be prefixes of each
                           other. (default: '[[[cogsh ]]] [[[end]]]')
  -C, --no-checksums       By default, cogshell emits a checksum after each output
                           end marker to detect manual edits to generated output. The
                           -C/--no-checksums flag tells it not to do that.
  -f, --force, --no-validate-checksums
                           By default, cogshell validates any existing post-output-end
                           checksums against the preceding output and raises an error
                           if they don't match (indicating manual edits have been made
                           to the output which would be clobbered). This makes checksum
                           validation failures not raise an error, but they still emit
                           warnings to stderr.
  -e, --exit-code          Exit nonzero if any files change (or would change,
                           with --no-write).
  -W, --no-write           Execute cogshell code blocks, but do not write output back to
                           files. Any side effects of the code blocks still happen.
      --check              Shortcut for --exit-code --no-write.
  -l, --list-changed       Write the name of each file whose contents changed to stdout.
  -d, --diff[=DIFF]        Write a diff for each changed file to stdout. Incompatible
                           with --list-changed. Optionally, provide a custom diff
                           command DIFF, a Bash string to which current and new file
                           path args are appended.
                           (default command: 'git diff --no-index --')

Blocks:

  A cogshell block is a span of text in a file containing three markers: (1) program
  start, (2) program end, and (3) output end.

  When a block is executed, the text between its program start and end markers
  (`[[[cogsh` to `]]]` by default) is interpreted as a Bash script and executed. Its
  stdout is then inserted into the file between the program end marker and the output
  end marker (`]]]` and `[[[end]]]` by default), replacing any previous content there.

  For example, if you run this file through cogshell:

    // This is my C++ file.
    ...
    /*[[[cogsh printf "void %s();\n" DoSomething DoAnotherThing DoLastThing ]]]*/
    //[[[end]]]
    ...

  it will come out like this:

    // This is my C++ file.
    ...
    /*[[[cogsh printf "void %s();\n" DoSomething DoAnotherThing DoLastThing ]]]*/
    void DoSomething();
    void DoAnotherThing();
    void DoLastThing();
    //[[[end]]]
    ...

  If the lines containing the program start and end markers share common indentation,
  then each non-blank line of the program's output is indented the same way.

  All blocks within a given file run in order, in a single Bash shell, from the file's
  directory, with 'set -euo pipefail' in effect so a failing command or missing variable
  fails the block.

Environment variables:

  The following environment variables are set before blocks are executed:

    $COGSH_FILE               Path of the file being processed (also provided at "$0")
    $COGSH_PROG_IDX           Index of the current block (starting at 1)
    $COGSH_PROG_START         Line number of the block's program start marker
    $COGSH_PREV_OUTPUT_START  Line number in $COGSH_FILE where previous output starts
    $COGSH_PREV_OUTPUT_END    Line number in $COGSH_FILE where previous output ends
    $COGSH_PREV_OUTPUT        Path to a file containing dedented previous output

Config files:

  By default, cogshell loads config from whichever of the following sources it
  finds first in the current directory, if any:
  - a file named `.cogshell.toml`,
  - a `[package.metadata.cogshell]` section in a Cargo.toml file, or
  - a `[tool.cogshell]` section in a pyproject.toml file

  cogshell does NOT recurse into parent directories looking for config; it stops
  if it finds nothing in the current directory.

  Example:

      # file: .cogshell.toml
      prologue = ["source helpers.sh"]
      suffix = "// ..."
      markers = ["[[[codegen", "]]]", "[[[end]]]"]
      output-checksums = true
      verify-checksums = true

      # individual paths can be provided different config
      [path."src/foo.cpp"]

      # prologue config accumulates: first config root prologue, then
      # path-specific prologue, then prologue from command line args.
      # all other config keys override, in that same order.
      prologue = ["do_a_thing() {", "...", "}"]

      # individual input paths may also be configured with an output path.
      output = "src/foo.cpp.out"

      # paths may also be named without additional configuration to tell
      # cogshell to process them by default. if cogshell is not passed any path
      # args on the command line, it processes any files named in its config.
      [path."src/bar.cpp"]
```
<!--{{{end}}} (sum: IRSeJcfj/o)-->
