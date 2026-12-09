# The README embeds `cogshell --help`, which contains the default markers, so its own
# block uses alternate markers.
README_MARKERS := {{{cogsh }}} {{{end}}}

.PHONY: readme
readme: ## Regenerate the generated sections of README.md
	cargo run -q -- --markers '$(README_MARKERS)' README.md
