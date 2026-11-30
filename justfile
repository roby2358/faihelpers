# Fai Helpers — static browser app in browser/, served over HTTP (ES modules need HTTP, not file://)
#
# Uses normal (non-shebang) recipes so `just` doesn't write an executable temp
# file — shebang recipes fail with "Permission denied" on WSL / NTFS mounts.

set shell := ["bash", "-cu"]

port := "8137"
ui_port := "8139"
pidfile := ".server.pid"

# List available recipes
default:
    @just --list

# Start a local HTTP server (npx serve) in the background; killed as a process group on `down`
up:
    @if [ -f "{{pidfile}}" ] && kill -0 "$(cat {{pidfile}})" 2>/dev/null; then \
        echo "Server already running (pid $(cat {{pidfile}})) at http://localhost:{{port}}"; \
    else \
        setsid nohup npx serve browser -l {{port}} >/dev/null 2>&1 & \
        echo $! > "{{pidfile}}"; \
        echo "Serving http://localhost:{{port}} (pid $(cat {{pidfile}}))"; \
    fi

# Stop the local HTTP server
down:
    @if [ ! -f "{{pidfile}}" ]; then \
        echo "No server pidfile found; nothing to stop."; \
    else \
        pid="$(cat {{pidfile}})"; \
        if kill -- -"$pid" 2>/dev/null || kill "$pid" 2>/dev/null; then \
            echo "Stopped server (pid $pid)"; \
        else \
            echo "No running process for pid $pid"; \
        fi; \
        rm -f "{{pidfile}}"; \
    fi

# Run the service (reads FAIHELPERS_DB, FAIHELPERS_PORT and OPENROUTER_API_KEY from .env)
serve:
    cargo run --release

# Run the Rust test suite
cc-test:
    cargo test

# Browser check of the Chat and Tasks tabs: builds the ui_fixture example (scripted model,
# in-memory database), serves it on ui_port, runs tests/ui/check.mjs in headless Chromium, stops it
cc-ui-check:
    cargo build --example ui_fixture
    cd tests/ui && npm install --silent --no-audit --no-fund
    cd tests/ui && npx playwright-core install chromium-headless-shell
    @target/debug/examples/ui_fixture {{ui_port}} & pid=$!; \
        trap 'kill $pid 2>/dev/null' EXIT; \
        for i in $(seq 50); do curl -sf -o /dev/null http://127.0.0.1:{{ui_port}}/ && break; sleep 0.2; done; \
        node tests/ui/check.mjs {{ui_port}}; status=$?; \
        if [ $status -eq 2 ]; then echo "cc-ui-check: no browser could be launched; the UI check was not run"; fi; \
        exit $status
