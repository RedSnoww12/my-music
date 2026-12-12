# Commandes du projet. `make` (sans argument) affiche l'aide.
# Windows : `choco install make` ou `winget install GnuWin32.Make`.

CARGO ?= cargo

.DEFAULT_GOAL := help
.PHONY: help setup fmt fmt-check lint test test-real check ci run build release package clean

help:
	@echo "My Music - commandes disponibles :"
	@echo ""
	@echo "  make setup       active les hooks git (a faire une fois apres le clone)"
	@echo "  make fmt         formate le code"
	@echo "  make lint        clippy, avertissements = erreurs"
	@echo "  make test        tests unitaires"
	@echo "  make test-real   tests reseau reels (yt-dlp requis, cookie.txt pour le compte)"
	@echo "  make check       fmt-check + lint + test (comme la CI)"
	@echo "  make run         lance l'app (debug)"
	@echo "  make release     compile la version optimisee"
	@echo "  make package     cree les paquets (cargo-packager)"
	@echo "  make clean       supprime les fichiers de compilation"

setup:
	git config core.hooksPath .githooks
	@echo "Hooks git actives : pre-commit, commit-msg, pre-push."

fmt:
	$(CARGO) fmt --all

fmt-check:
	$(CARGO) fmt --all -- --check

lint:
	$(CARGO) clippy --all-targets -- -D warnings

test:
	$(CARGO) test

test-real:
	$(CARGO) test real_ -- --ignored --nocapture --test-threads=1

check: fmt-check lint test

ci: check

run:
	$(CARGO) run

build:
	$(CARGO) build

release:
	$(CARGO) build --release

package: release
	$(CARGO) packager --release

clean:
	$(CARGO) clean
