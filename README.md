<div align="center">
  <img src=".github/assets/logo.png" alt="PCTX Logo" style="height: 128px">
  <h1>pctx</h1>

[![Made by](https://img.shields.io/badge/MADE%20BY-Port%20of%20Context-1e40af.svg?style=for-the-badge&labelColor=0c4a6e)](https://portofcontext.com)

[![NPM Version](https://img.shields.io/npm/v/%40portofcontext%2Fpctx)](https://www.npmjs.com/package/@portofcontext/pctx)
[![Rust](https://img.shields.io/badge/rust-1.100%2B-green.svg)](https://www.rust-lang.org)
[![Python](https://img.shields.io/pypi/v/pctx-client?color=blue)](https://pctx.readthedocs.io/en/latest/)

</div>

<div align="center">

The open source framework to connect AI agents to tools and mcp with [Code Mode](#what-is-code-mode)

</div>

<div align="center">
<br>
<sub>— &nbsp; T R U S T E D &nbsp; B Y &nbsp; —</sub>
<br><br>
<a href="https://goose-docs.ai/docs/guides/managing-tools/code-mode/"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/block-logo-white.png"><img src=".github/assets/block-logo.png" alt="Block" height="22"></picture></a> &nbsp;&nbsp;&nbsp;&nbsp; <a href="https://www.sentient.xyz"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sentient-logo-white.svg"><img src=".github/assets/sentient-logo.svg" alt="Sentient" height="22"></picture></a>
</div>

## Install

```bash
# Homebrew
brew install portofcontext/tap/pctx

# cURL
curl --proto '=https' --tlsv1.2 -LsSf https://raw.githubusercontent.com/portofcontext/pctx/main/install.sh | sh

# npm
npm i -g @portofcontext/pctx
```

## Core Functionality

pctx can be run as a scalable session server for Code Mode or as a lightweight unified MCP server that exposes Code Mode functionality for registered upstream MCP servers.

```bash
# Start the Code Mode session server for the Python SDK
pctx code-mode serve

# Start Code Mode as a unified MCP server
pctx code-mode init
pctx code-mode dev
```

## Python SDK

Use the Python SDK if building agents in Python and want to run Code Mode with custom tools and/or MCP servers. The Python SDK is an HTTP client to the `pctx` server.

```bash
pip install pctx-client
```

```python
from pctx_client import Pctx, tool
from agents import Agent # Use any Agent SDK
from agents.run import Runner # This example is OpenAI Agents SDK

@tool
def get_weather(city: str) -> str:
    """Get weather information for a given city."""
    return f"It's always sunny in {city}!"

pctx = Pctx(tools=[get_weather]) # or with mcp: servers=[your_mcp]

tools = pctx.openai_agents_tools() # Run Code Mode with any Agent SDK
agent = Agent(
    name="GreatCoder",
    model="litellm/openrouter/openai/gpt-oss-120b",
    instructions="You run code to complete complex tasks.",
    tools=tools,
)
```

### Links

- [Python SDK Quickstart and Docs](./pctx-py/README.md)
- [Python API Reference](https://pctx.readthedocs.io/en/latest/)

## Node SDK

Coming soon

## Unified MCP

Use the unified MCP to run Code Mode with MCP servers and want to persist the authentication connections and you do not need to use agent tools (non-mcp tools).

```bash
# Initialize config for upstream mcp connections
pctx code-mode init

# Add HTTP or stdio MCP servers
pctx code-mode add stripe https://mcp.stripe.com
pctx code-mode add memory --command "npx -y @modelcontextprotocol/server-memory"

# Start as HTTP server (dev mode with UI)
pctx code-mode dev

# Or start as stdio MCP server
pctx code-mode start --stdio
```

For complete CLI documentation, see [CLI.md](docs/CLI.md).
For configuration options, see [Configuration Guide](docs/config.md).

<img width="1020" height="757" alt="Screenshot 2025-11-21 at 11 03 20 AM" src="https://github.com/user-attachments/assets/d61be46d-5a4b-40fd-953a-7dc725266e63" />

## What is pctx?

`pctx` sits between AI agents and MCP servers. It aggregates multiple upstream MCP servers, handles authentication, and exposes tools through a unified [Code Mode](#what-is-code-mode) interface. Instead of agents managing connections to individual MCP servers, they connect once to pctx.

## What is Code Mode?

Code mode replaces sequential tool calling with code execution. Rather than an agent calling tools one at a time and passing results through its context window, it writes code that executes in a sandbox. Read Anthropic's overview [here](https://www.anthropic.com/engineering/code-execution-with-mcp).

**Traditional MCP flow**:

1. Agent calls `getSheet(id)`
2. Server returns 1000 rows → agent's context
3. Agent calls `filterRows(criteria)`
4. Server returns 50 rows → agent's context

**With Code Mode**:

```typescript
const sheet = await gdrive.getSheet({ sheetId: "abc" });
const orders = sheet.filter((row) => row.status === "pending");
console.log(`Found ${orders.length} orders`);
```

**Result:** 98.7% reduction in tokens (150k → 2k) for this multi-step operation.

## Features

- **Code Mode interface**: Tools exposed as code functions for efficient agent interaction. See [Code Mode Guide](docs/code-mode.md).
- **Upstream MCP server aggregation**: Connect to multiple MCP servers through a single interface, with persistent upstream sessions across `execute_typescript` calls. See [Upstream MCP Servers Guide](docs/upstream-mcp-servers.md).
- **Simple config with CLI**: Create the pctx.json config with a simple CLI. pctx.json manages auth, upstream MCPs, logging, and more. See [Config Guide](docs/config.md).
- **Secure authentication**: Source secrets from environment variables, system keychain, and external commands. See [Authentication Section](docs/config.md#authentication) in the CLI configuration docs for more details.

## Security

- LLM generated code is type checked, then runs in an isolated [Boa](https://boajs.dev) JavaScript sandbox. Its only way out is calling the configured MCP tools.
- No filesystem, environment, network, or system access.
- MCP clients are authenticated in pctx. LLMs can never see your auth.

## Update

Depending on the installation method (Homebrew/npm/cURL) the update method is different. Run `which pctx` if you are unsure what you used to install it.

```bash
# Homebrew update
brew upgrade pctx

# cURL update
pctx-update

# npm update
npm upgrade -g @portofcontext/pctx

```

## Develop

Client SDK development: see the README in [`pctx-py/`](./pctx-py).

### Install

1. Install Rust with [rustup](https://rustup.rs). `rust-toolchain.toml` pins the version, and rustup installs it on the first `cargo` command.
2. Install [Go](https://go.dev/dl/), at the version in `.go-version` or newer, and `git`. `pctx_checker`'s build script clones `microsoft/TypeScript` and builds its type checker with Go, so the first build takes a few minutes.
3. On Windows, also install [NASM](https://www.nasm.us) (`choco install nasm`), which `aws-lc-sys` needs.
4. Install the cargo tools the aliases and snapshot tests use:

   ```bash
   cargo install cargo-watch cargo-insta
   ```

5. Build and run the CLI. `cargo pctx` is an alias for `cargo run -p pctx --`, so it prints the root help:

   ```bash
   cargo pctx --help
   ```

Other aliases in `.cargo/config.toml`:

```bash
cargo dev     # rebuild and restart `pctx code-mode serve` on source changes (dev-v, dev-vv for more logging)
cargo lint    # clippy exactly as CI runs it
cargo test --workspace
```

### Crates

| Crate | Purpose |
| --- | --- |
| [`pctx`](./crates/pctx) | The `pctx` CLI binary: `code-mode` config commands (`init`, `add`, `list`, `remove`) and servers (`start`, `dev`, `serve`). |
| [`pctx_code_mode`](./crates/pctx_code_mode) | Code Mode: turns tool sets into TypeScript (catalog or sidecar disclosure), runs agent scripts against them, and routes tool calls to callbacks or MCP servers. Published to crates.io. |
| [`pctx_codegen`](./crates/pctx_codegen) | Generates TypeScript types, function signatures and namespaces from tools' JSON Schemas. |
| [`pctx_checker`](./crates/pctx_checker) | Type checks scripts with the TypeScript native checker (Go), built as a static library and linked into the binary. |
| [`pctx_executor`](./crates/pctx_executor) | Type checks a script, strips its types and runs it on the Boa JavaScript engine with a timeout and loop limit. |
| [`pctx_registry`](./crates/pctx_registry) | Registries of callback tools and upstream MCP servers, and the MCP connection pool. |
| [`pctx_config`](./crates/pctx_config) | The `pctx.json` config: upstream servers, auth, logging and telemetry. |
| [`pctx_session_server`](./crates/pctx_session_server) | HTTP and WebSocket server for Code Mode sessions, used by `pctx code-mode serve` and the Python SDK. |
| [`pctx_mcp_server`](./crates/pctx_mcp_server) | The unified MCP server behind `pctx code-mode start` and `dev`. |
| [`pctx_fixtures`](./crates/pctx_fixtures) | Shared TypeScript script fixtures, their expected results, and the ledger tools they call. |
| [`pctx_integration`](./crates/pctx_integration) | The `pctx-integration` binary: runs the fixtures and MCP checks against a built `pctx` on a machine without Go, Rust or Node. |

## Learn More

- [Model Context Protocol (MCP)](https://modelcontextprotocol.io/)
- [Code execution with MCP by Anthropic](https://www.anthropic.com/engineering/code-execution-with-mcp)
- [Code Mode explanation by Cloudflare](https://blog.cloudflare.com/code-mode/)
