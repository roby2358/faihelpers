# Fai Helpers — a local Rust service (src/) that serves the web UI in web/; browser/ is the frozen earlier app
#
# Uses normal (non-shebang) recipes so `just` doesn't write an executable temp
# file — shebang recipes fail with "Permission denied" on WSL / NTFS mounts.

set shell := ["bash", "-cu"]

ui_port := "8139"
browser_port := "8138"
pidfile := ".server.pid"
logfile := ".server.log"
browser_pidfile := ".browser.pid"

# List available recipes
default:
    @just --list

# Build the service and start it in the background (reads .env and .env.secrets); output goes to .server.log
up:
    @if [ -f "{{pidfile}}" ] && kill -0 "$(cat {{pidfile}})" 2>/dev/null; then \
        echo "Service already running (pid $(cat {{pidfile}}))"; \
    else \
        cargo build --release && \
        { setsid nohup target/release/faihelpers >{{logfile}} 2>&1 & echo $! > "{{pidfile}}"; } && \
        sleep 1 && \
        if kill -0 "$(cat {{pidfile}})" 2>/dev/null; then \
            echo "Service started (pid $(cat {{pidfile}})): $(grep -o 'http://[^ ]*' {{logfile}} || echo 'see {{logfile}}')"; \
        else \
            echo "Service exited at start:"; cat {{logfile}}; rm -f "{{pidfile}}"; exit 1; \
        fi; \
    fi

# Stop the service started by up
down:
    @if [ ! -f "{{pidfile}}" ]; then \
        echo "No service pidfile found; nothing to stop."; \
    else \
        pid="$(cat {{pidfile}})"; \
        if kill -- -"$pid" 2>/dev/null || kill "$pid" 2>/dev/null; then \
            echo "Stopped service (pid $pid)"; \
        else \
            echo "No running process for pid $pid"; \
        fi; \
        rm -f "{{pidfile}}"; \
    fi

# Run the service in the foreground (reads FAIHELPERS_DB and FAIHELPERS_PORT from .env, OPENROUTER_API_KEY from .env.secrets)
serve:
    cargo run --release

# Serve the frozen browser implementation in browser/ (npx serve) in the background
browser-up:
    @if [ -f "{{browser_pidfile}}" ] && kill -0 "$(cat {{browser_pidfile}})" 2>/dev/null; then \
        echo "Browser app already served (pid $(cat {{browser_pidfile}})) at http://localhost:{{browser_port}}"; \
    else \
        setsid nohup npx serve browser -l {{browser_port}} >/dev/null 2>&1 & \
        echo $! > "{{browser_pidfile}}"; \
        echo "Serving browser/ at http://localhost:{{browser_port}} (pid $(cat {{browser_pidfile}}))"; \
    fi

# Stop serving the frozen browser implementation
browser-down:
    @if [ ! -f "{{browser_pidfile}}" ]; then \
        echo "No browser pidfile found; nothing to stop."; \
    else \
        pid="$(cat {{browser_pidfile}})"; \
        if kill -- -"$pid" 2>/dev/null || kill "$pid" 2>/dev/null; then \
            echo "Stopped browser server (pid $pid)"; \
        else \
            echo "No running process for pid $pid"; \
        fi; \
        rm -f "{{browser_pidfile}}"; \
    fi

# Run the Rust test suite
cc-test:
    cargo test

# Check the five tabs in headless Chromium against the ui_fixture example (scripted model, in-memory database)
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
