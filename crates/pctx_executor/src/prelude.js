// Runtime prelude: the globals scripts see. `__ops` holds the host functions and is removed
// before user code runs.
(() => {
const ops = globalThis.__ops;
delete globalThis.__ops;

globalThis.process = {
  env: {},
  cwd: () => "/",
  platform: "linux",
  version: "v20.0.0",
  versions: { node: "20.0.0" },
  argv: [],
  stdout: { write: () => {} },
  stderr: { write: () => {} },
};

globalThis.queueMicrotask = (callback) => {
  Promise.resolve().then(() => callback());
};

function formatConsoleArgs(...args) {
  return args
    .map((arg) => {
      if (typeof arg === "string") return arg;
      if (arg === null) return "null";
      if (arg === undefined) return "undefined";
      try {
        return JSON.stringify(arg);
      } catch {
        return String(arg);
      }
    })
    .join(" ");
}

const stdout = (...args) => ops.write(1, formatConsoleArgs(...args));
const stderr = (...args) => ops.write(2, formatConsoleArgs(...args));
globalThis.console = { log: stdout, info: stdout, debug: stdout, warn: stderr, error: stderr };

globalThis.invokeInternal = async function invokeInternal(call) {
  return await ops.invoke(call.name, call.arguments);
};
})();
