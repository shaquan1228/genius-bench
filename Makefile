.PHONY: all check check-go check-release-crap clean install-hooks

CARGO ?= cargo
PYTHON ?= python3
UV ?= uv
KERNEL_PYTHON ?= 3.12
BUNDLE ?= bundle
RUBY ?= ruby

all: check

check:
	$(PYTHON) scripts/check.py --cargo "$(CARGO)" --uv "$(UV)" --python "$(KERNEL_PYTHON)" --bundle "$(BUNDLE)" --ruby "$(RUBY)"

check-go:
	$(PYTHON) bindings/go/check.py --cargo "$(CARGO)"

check-release-crap:
	$(UV) run --no-project --python 3.12 \
	    --with coverage==7.13.1 --with radon==6.0.1 \
	    --with tree-sitter==0.25.2 --with tree-sitter-bash==0.25.1 \
	    python scripts/check_release_crap.py

clean:
	rm -rf target conformance/target bindings/go/rust/target bindings/ruby/target bindings/ruby/tmp bindings/ruby/pkg bindings/ruby/LICENSE bindings/python/dist

install-hooks:
	git config core.hooksPath .githooks
