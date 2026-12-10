# Integration tests on every release target

## Goal
Run the CLI integration tests (`scripts/test-mcp-cli.sh`) and the Python integration tests (`pytest --integration`) against the release binary of all seven targets, not only `x86_64-unknown-linux-gnu`.

## Where things stand (#214)
- [`ci.yaml`](../.github/workflows/ci.yaml)'s `targets` job builds the release binary for each target, runs [`check-linkage.sh`](../scripts/check-linkage.sh) and [`smoke-binary.sh`](../scripts/smoke-binary.sh), and uploads it as `pctx-<target>`.
- `cli-tests` and `python-integration-tests` depend on the whole `targets` matrix and test only the `pctx-x86_64-unknown-linux-gnu` artifact. GitHub can't depend on one leg of a matrix, so both wait for the slowest target, probably Windows.

## Approach
Move both suites into the end of each `targets` job, after the smoke test. Each target is then tested as soon as its own build finishes, without uploading or downloading the binary, and the two separate jobs go away.

| Target | Runs in | Expected to need |
|---|---|---|
| `aarch64-apple-darwin`, `x86_64-apple-darwin` | macOS runner | nothing |
| `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` | `manylinux_2_28` container | Node and uv installed in the container |
| `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | Ubuntu runner (static binary) | nothing |
| `x86_64-pc-windows-msvc` | Windows runner | fixes to `test-mcp-cli.sh` (below) |

## Checklist

### 1. Windows fixes to `scripts/test-mcp-cli.sh`
- [ ] Check whether `pctx` can start a stdio server configured as `"command": "npx"` on Windows. `npx` is `npx.cmd` there, and Rust's `Command` probably won't find a `.cmd` by bare name.
  - [ ] If it can't, decide whether `pctx` should resolve `.cmd`/`.bat` through `PATHEXT` itself, since Windows users write `"npx"` in configs too. If yes, fix it in `pctx` (with a test) rather than in the script.
  - [ ] Otherwise, use `npx.cmd` in the test config on Windows.
- [ ] Point the filesystem server at the test's temp directory instead of `/tmp`; on Windows pass it through `cygpath -m`.
- [ ] Confirm the cleanup works in Git Bash: `kill` of the background `pctx`, and `lsof` (missing on Windows; already `|| true`).
- [ ] Confirm the "Show server logs" step finds the log: it searches `/tmp`, but the script writes it to `mktemp -d`.

### 2. Run both suites in the `targets` job
- [ ] Add `actions/setup-node` and `astral-sh/setup-uv` (plus `setup-python` on the runners) to the `targets` job.
- [ ] In the `manylinux_2_28` containers, check that Node (22, which needs glibc 2.28) and uv install and run. manylinux ships Python under `/opt/python`; choose one and put it on `PATH`, or let uv download one.
- [ ] Add a step that runs `scripts/test-mcp-cli.sh` with `PCTX_CMD="$BIN"`.
- [ ] Add steps that start `"$BIN" code-mode serve --no-banner` in the background, wait for `/health`, and run `uv run pytest --integration -v` in `pctx-py`. Show the server log on failure.
- [ ] Give the test steps a `timeout-minutes` so a hung server fails the job instead of using the 6-hour default.
- [ ] Delete the `cli-tests` and `python-integration-tests` jobs and the `upload-artifact` step, unless the binaries are still wanted as downloads from CI runs.

### 3. Verify
- [ ] All seven `targets` jobs pass both suites on a pull request.
- [ ] Break something target-specific on purpose (e.g. a wrong `npx` command on Windows only) and confirm only that target fails.
- [ ] Compare the `targets` job wall time with the current setup; record it in the PR.
- [ ] Update `RELEASING.md` (the paragraph on the `targets` job) to say the integration tests run there.

## Open questions
- Should Python-only changes (`pctx-py/**`) keep triggering the full seven-target build? If that's too slow, split the trigger: Python-only changes run `ci-python.yaml` plus a single Linux integration run.
- Is the musl run worth doing in an Alpine container as well, to catch anything that assumes a glibc host (for example, `npx` servers with native modules)?
