# CogShell: Generate parts of files with shell scripts

Embed generated content inside other files using shell scripts.

Directly inspired by [@nedbat](https://github.com/nedbat)'s [`cog`](https://github.com/nedbat/cog), but rewritten from the ground up to focus on Bash instead of Python.

### LLM Disclosure

The idea for this tool, its architecture, and the initial draft of its implementation were fully human-written. LLM assistance has since been used to finish off implementation, fix bugs, and refactor elements of it. Its design and direction are fully human-owned though, and all code going into this tool is either written or reviewed by me.

## Usage

<!--{{{cogsh
echo '```'
HERE="$COGSH_SOURCE"
THERE=src/args/help.txt
if test "$HERE" -nt "$THERE"; then
  echo "$HERE newer; syncing back to $THERE" >&2
  cat "$COGSH_BLOCK_OUTPUT_PREV" | tail -n+2 | head -n-1 | tee "$THERE"
else
  echo "$THERE newer; syncing back to $HERE" >&2
  cat src/args/help.txt
fi
echo '```'
}}}-->
```
CogShell: Generate parts of files with shell scripts

Usage: cogshell [OPTIONS] FILE...

Runs the shell code embedded in each FILE, and replaces the previous output of
each block with the new output. Each FILE is modified in place unless --output
is given; "-" reads from stdin and writes to stdout.

Arguments:
  FILE...                  Files to process ("-" for stdin)

Options:
  -o, --output OUTNAME     Write output to OUTNAME ("-" for stdout) instead of
                           modifying FILE in place. Requires a single FILE.
  -p, --prologue CODE      Shell code to run once per file, before the first
                           block. May be repeated.
  -c, --checksum           Append a checksum after each output end marker, to
                           detect manual edits to generated output
  -s, --suffix SUFFIX      Append SUFFIX to each non-blank line of output
      --markers MARKERS    The program start, program end, and output end
                           markers, separated by spaces
                           [default: '[[[cogsh ]]] [[[end]]]']
      --check              Don't modify any files; instead, list the files that
                           would change and exit with status 5 if there are any.
                           Blocks are still run, so their side effects still
                           happen. Can't be used with --output.
      --diff               With --check, show a diff of each file that would
                           change, by running the bash command $COGSHELL_DIFF
                           (default: 'git diff --no-index --') with the current
                           and new file paths appended
  -h, --help               Print help
  -V, --version            Print version

Blocks:
  All blocks in a file run in order, in a single bash shell, from the file's
  directory, with 'set -euo pipefail' in effect (so a failing command or an
  unset variable fails the block). A block's stdout replaces the lines between
  its program end and output end markers. For example:

    <!--[[[cogsh
    for n in 1 2; do echo "- item $n"; done
    ]]]-->
    - item 1
    - item 2
    <!--[[[end]]]-->

  Blocks can read these environment variables:
    COGSH_SOURCE             Path of the file being processed
    COGSH_BLOCK_NUM          Index of the current block (starting at 1)
    COGSH_BLOCK_LINE         Line number of the block's program start marker
    COGSH_BLOCK_OUTPUT_PREV  Path to a file containing the block's previous output
```
<!--{{{end}}}-->
