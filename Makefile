# The README embeds `cogshell --help`, which contains the default markers, so its own
# block uses alternate markers.
README_MARKERS := {{{cogsh }}} {{{end}}}

.PHONY: readme
readme: ## Regenerate the generated sections of README.md
	cargo run -q -- --markers '$(README_MARKERS)' README.md

.PHONY: check-readme
check-readme: ## Fail if the generated sections of README.md are out of date
	cargo run -q -- --markers '$(README_MARKERS)' --check --diff README.md
