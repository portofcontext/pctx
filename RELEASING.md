# Release Process

## Prerequisites

- Write access to the repository
- Ability to trigger GitHub Actions workflows
- Access to publish to crates.io
- Go (see [`.go-version`](.go-version)) and git, to build `pctx_checker`

## Release Workflow

pctx uses [cargo-dist](https://github.com/axodotdev/cargo-dist) for automated releases. The workflow is triggered manually via GitHub Actions workflow dispatch.

### Step-by-Step Process

#### 1. Publish to crates.io

Publish the Rust library crates first, so the binary release is built from the same crate versions:

```bash
make publish-crates
```

This runs locally using `cargo-smart-release` to handle multi-crate dependencies. It publishes them in dependency order: `pctx_checker` before `pctx_executor`, and `pctx_executor` before `pctx_code_mode`.

#### 2. Prepare the Release

Update the version number in the package manifest:

```bash
# Edit crates/pctx/Cargo.toml and update the version field
# Example: version = "0.2.0"
```

#### 3. Update the Changelog

Edit [CHANGELOG.md](CHANGELOG.md) following [Keep a Changelog](https://keepachangelog.com/) format:

```markdown
## [0.2.0] - 2025-11-10

### Added
- New feature description

### Changed
- Changed feature description

### Fixed
- Bug fix description
```

Update the comparison links at the bottom:

```markdown
[0.2.0]: https://github.com/portofcontext/pctx/compare/v0.1.0...v0.2.0
```

#### 4. Commit and Push Changes

```bash
git add crates/pctx/Cargo.toml CHANGELOG.md Cargo.lock
git commit -m "chore: prepare release v0.2.0"
git push origin main
```

#### 5. Trigger the Release

1. Go to [GitHub Actions](https://github.com/portofcontext/pctx/actions/workflows/release.yml)
2. Click "Run workflow"
3. Enter the tag name (e.g., `v0.2.0`)
4. Click "Run workflow"

The workflow will:
- Build binaries for all supported platforms (Linux, macOS, Windows)
- Create installers (shell, Homebrew, npm)
- Generate checksums and attestations for supply chain security
- Create a GitHub Release with all artifacts
- Publish Homebrew formula to the tap repository

#### 6. Verify the Release

Once the workflow completes (~15-20 minutes):

1. Check the [Releases page](https://github.com/portofcontext/pctx/releases)
2. Verify all platform binaries are present
3. Test the installation methods:

```bash
# Shell installer (Linux/macOS)
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/portofcontext/pctx/releases/latest/download/pctx-installer.sh | sh

# Homebrew (macOS/Linux)
brew install portofcontext/tap/pctx

# npm (all platforms)
npm install -g @portofcontext/pctx
```


## Release Types

### Stable Releases

Version format: `v1.0.0`, `v1.2.3`

- Fully tested and production-ready
- Published to all distribution channels
- Creates a standard GitHub Release

### Pre-releases

Version format: `v1.0.0-alpha.1`, `v1.0.0-beta.2`, `v1.0.0-rc.1`

- For testing and early access
- Marked as "pre-release" on GitHub
- May not be published to all channels

## Distribution Channels

### GitHub Releases

All releases are published to GitHub Releases with:
- Pre-built binaries for all platforms
- Source archives
- SHA256 checksums
- GitHub Attestations for supply chain security
- Auto-generated release notes from CHANGELOG.md

### Installers

#### Shell Script (Linux/macOS)

```bash
curl --proto '=https' --tlsv1.2 -LsSf \
  https://github.com/portofcontext/pctx/releases/latest/download/pctx-installer.sh | sh
```

Features:
- Detects platform automatically
- Verifies checksums
- Installs to `~/.local/bin`

#### Homebrew (macOS/Linux)

```bash
brew tap portofcontext/tap
brew install pctx
```

Auto-updated when releases are published.

#### npm (all platforms)

```bash
npm install -g @portofcontext/pctx
```

Provides pre-built native binaries for Node.js users.

## Platform Support

pctx is built for the following platforms:

- **Linux**: x86_64 (glibc and musl), aarch64 (glibc and musl)
- **macOS**: x86_64 (Intel), aarch64 (Apple Silicon)
- **Windows**: x86_64 (MSVC)

Every target is built natively on its own runner, because cgo can't cross-compile the Go checker. `dist-workspace.toml` sets the runners (`github-custom-runners`) and `.github/build-setup.yml` holds the extra build steps (Go, NASM on Windows); `release.yml` is generated from them, so run `dist generate` after changing either and never edit `release.yml` by hand. `.cargo/config.toml` holds the settings every build shares: static C runtime on Windows, macOS 13.0 minimum, `musl-gcc` for musl.

The glibc builds run in `manylinux_2_28` containers, so the binaries need at most glibc 2.28. The `targets` job in `ci.yaml` builds every target the same way (profile `dist`) on each pull request and checks what the binary links (`scripts/check-linkage.sh`). It also runs `cargo test` for that target, in the dev profile. The `binary` job then runs that target's binary on a clean runner with Go removed, using `pctx-integration` and the script fixtures in `crates/pctx_fixtures/scripts`.

## Best Practices

1. **Always update CHANGELOG.md** before releasing
2. **Test locally** with `dist plan` and `dist build`
3. **Use semantic versioning** (MAJOR.MINOR.PATCH)
4. **Tag after merging to main** to ensure clean builds
5. **Monitor the release workflow** to catch issues early

## Getting Help

- [cargo-dist documentation](https://opensource.axo.dev/cargo-dist/)
- [GitHub Discussions](https://github.com/portofcontext/pctx/discussions)
- [Issue tracker](https://github.com/portofcontext/pctx/issues)

