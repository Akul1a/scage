.PHONY: all build release test fmt clippy clean install check

all: build

build:
	cargo build

release:
	cargo build --release

test:
	cargo test

fmt:
	cargo fmt --all

clippy:
	cargo clippy --all-targets -- -D warnings

check: fmt clippy test

clean:
	cargo clean

PREFIX ?= /usr/local

install: release
	install -Dm755 target/release/scage $(DESTDIR)$(PREFIX)/bin/scage
