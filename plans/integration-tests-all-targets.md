# Integration tests on every release target

## Goal
Run the Python integration tests (`pytest --integration`) against the release binary of all seven targets, not only `x86_64-unknown-linux-gnu`. The CLI and MCP checks already run on every target, as `pctx-integration mcp` in `ci.yaml`'s `binary` job (#219).

## Where things stand (#214)
- [`ci.yaml`](../.github/workflows/ci.yaml)'s `targets` job builds the release binary for each target, runs [`check-linkage.sh`](../scripts/check-linkage.sh) and [`smoke-binary.sh`](../scripts/smoke-binary.sh), and uploads it as `pctx-<target>`.
- `python-integration-tests` depends on the whole `targets` matrix and tests only the `pctx-x86_64-unknown-linux-gnu` artifact. GitHub can't depend on one leg of a matrix, so it waits for the slowest target, probably Windows.

## Approach
Move the suite into the end of each `targets` job, after the smoke test. Each target is then tested as soon as its own build finishes, without uploading or downloading the binary, and the separate job goes away.

| Target | Runs in | Expected to need |
|---|---|---|
| `aarch64-apple-darwin`, `x86_64-apple-darwin` | macOS runner | nothing |
| `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` | `manylinux_2_28` container | uv installed in the container |
| `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | Ubuntu runner (static binary) | nothing |
| `x86_64-pc-windows-msvc` | Windows runner | nothing |

## Checklist

### 1. Run the suite in the `targets` job
- [ ] Add `astral-sh/setup-uv` (plus `setup-python` on the runners) to the `targets` job.
- [ ] In the `manylinux_2_28` containers, check that uv installs and runs. manylinux ships Python under `/opt/python`; choose one and put it on `PATH`, or let uv download one.
- [ ] Add steps that start `"$BIN" code-mode serve --no-banner` in the background, wait for `/health`, and run `uv run pytest --integration -v` in `pctx-py`. Show the server log on failure.
- [ ] Give the test steps a `timeout-minutes` so a hung server fails the job instead of using the 6-hour default.
- [ ] Delete the `python-integration-tests` job.

### 2. Verify
- [ ] All seven `targets` jobs pass the suite on a pull request.
- [ ] Break something target-specific on purpose and confirm only that target fails.
- [ ] Compare the `targets` job wall time with the current setup; record it in the PR.
- [ ] Update `RELEASING.md` (the paragraph on the `targets` job) to say the integration tests run there.

## Open questions
- Should Python-only changes (`pctx-py/**`) keep triggering the full seven-target build? If that's too slow, split the trigger: Python-only changes run `ci-python.yaml` plus a single Linux integration run.
- Is the musl run worth doing in an Alpine container as well, to catch anything that assumes a glibc host (for example, `npx` servers with native modules)?
- A `pctx-integration` check against real npm MCP servers (which `scripts/test-mcp-cli.sh` ran before #219) would hit this on Windows: `npx` is `npx.cmd` there, and Rust's `Command` probably won't find a `.cmd` by bare name. Should `pctx` resolve `.cmd`/`.bat` through `PATHEXT` itself, since Windows users write `"npx"` in configs too?
