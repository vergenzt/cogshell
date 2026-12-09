# CogShell: Generate parts of files with shell scripts

Embed generated content inside other files using shell scripts.

Directly inspired by @nedbat's [`cog`](https://github.com/nedbat/cog), but rewritten from the ground up, and focused on executing shell script snippets instead of Python.

## Usage

<!--[[[cogsh
echo '```'
cargo run -q -- --help
echo '```'
]]]-->
```
CogShell: Generate parts of files with shell scripts

Usage: cogshell [-o=OUTNAME] [-p=PROLOGUE]... [-c] [-s=SUFFIX] [--markers=<'START END END-OUTPUT'>]
FILE...

Available positional items:
    FILE                     Files to process ("-" for stdin)

Available options:
    -o, --output=OUTNAME     Write the output to OUTNAME ("-" for stdout) instead of modifying FILE
                             in place
    -p, --prologue=PROLOGUE  Shell code run once per file (in the same shell) before the first
                             block. May be repeated.
    -c, --checksum           Append a checksum after each output end marker, to detect manual edits
                             to generated output
    -s, --suffix=SUFFIX      Append SUFFIX to each non-blank line of generated output
        --markers=<'START END END-OUTPUT'>  The three markers delimiting CogShell blocks, separated
                             by spaces: program start, program end, and output end
                             [default: [[[cogsh ]]] [[[end]]]]
    -h, --help               Prints help information
    -V, --version            Prints version information

```
<!--[[[end]]]-->
