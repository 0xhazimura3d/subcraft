# SubCraft Desktop Studio (Tauri v2 + Pure Rust whisper.cpp + Svelte 5)
#
# Quick start:
#   make setup      # install dependencies and generate desktop icons
#   make dev        # launch SubCraft in dev mode
#   make build      # build production desktop installers (AppImage / RPM / DEB)
#   make test       # run Rust cargo test, svelte-check, Vitest, and 5k-cue benchmark

SHELL := /bin/bash

TAURI_BIN := ./node_modules/.bin/tauri

# Auto-detect libclang for whisper-rs bindgen on Fedora/Linux
LIBCLANG_AUTO := $(shell if [ -d /usr/lib64/rocm/llvm/lib ] && [ -f /usr/lib64/rocm/llvm/lib/libclang.so ]; then echo /usr/lib64/rocm/llvm/lib; elif [ -d /usr/lib64 ]; then echo /usr/lib64; fi)
export LIBCLANG_PATH ?= $(LIBCLANG_AUTO)

# Strip local host & home directory paths from compiled Rust binaries for privacy & reproducibility
export RUSTFLAGS ?= --remap-path-prefix=$(HOME)=/build --remap-path-prefix=$(CURDIR)=/src

.DEFAULT_GOAL := help
.PHONY: help setup dev build check test bench icons clean \
        desktop-setup desktop-dev desktop-build desktop-check desktop-test

help: ## Show available make targets
	@echo "SubCraft — available targets:"
	@echo
	@awk 'BEGIN {FS = ":.*## "}; /^[a-zA-Z_-]+:.*## / {printf "  \033[36m%-16s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)
	@echo
	@echo "Examples:"
	@echo "  make setup"
	@echo "  make dev"
	@echo "  make build"
	@echo "  make test"

setup: ## Install dependencies and generate Tauri app icons
	@if command -v bun >/dev/null 2>&1; then bun install; else npm install; fi
	$(TAURI_BIN) icon assets/icon-512.png -o src-tauri/icons
	@echo "✅ Setup complete. Run 'make dev' to launch SubCraft."

icons: ## Regenerate desktop icons from assets/icon-512.png
	$(TAURI_BIN) icon assets/icon-512.png -o src-tauri/icons

dev: ## Launch SubCraft in development mode
	$(TAURI_BIN) dev

build: ## Build production desktop binary & installers (AppImage/RPM/DEB)
	@if [ -n "$$TAURI_SIGNING_PRIVATE_KEY" ]; then \
		NO_STRIP=true $(TAURI_BIN) build; \
	elif [ -f "$$HOME/.tauri/subcraft.key" ]; then \
		TAURI_SIGNING_PRIVATE_KEY="$$(cat "$$HOME/.tauri/subcraft.key")" NO_STRIP=true $(TAURI_BIN) build; \
	else \
		echo "ℹ️  No signing key found; building unsigned local bundles (set TAURI_SIGNING_PRIVATE_KEY to sign)."; \
		NO_STRIP=true $(TAURI_BIN) build --config '{"bundle":{"createUpdaterArtifacts":false}}'; \
	fi

check: ## Type-check Svelte 5 frontend and cargo check Rust backend
	npm run check
	cargo check --manifest-path src-tauri/Cargo.toml

test: ## Run all Rust tests, Svelte type-check, Vitest unit tests, and 5k-cue benchmarks
	cargo test --manifest-path src-tauri/Cargo.toml
	npm run check
	npm test
	npm run bench

bench: ## Run 5,000-cue frontend performance benchmark
	npm run bench

clean: ## Remove frontend and Rust build artifacts
	rm -rf dist src-tauri/target
	@echo "✅ Cleaned build artifacts."

# Convenient aliases
desktop-setup: setup
desktop-dev: dev
desktop-build: build
desktop-check: check
desktop-test: test
