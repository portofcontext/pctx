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

let nextTimerId = 1;
const activeTimers = new Map();

globalThis.setTimeout = (callback, delay = 0, ...args) => {
  const id = nextTimerId++;
  activeTimers.set(id, { type: "timeout", cancelled: false });
  ops.sleep(Math.max(0, delay)).then(() => {
    const timer = activeTimers.get(id);
    if (timer && !timer.cancelled) {
      activeTimers.delete(id);
      callback(...args);
    }
  });
  return id;
};

globalThis.clearTimeout = (id) => {
  const timer = activeTimers.get(id);
  if (timer) {
    timer.cancelled = true;
    activeTimers.delete(id);
  }
};

globalThis.setInterval = (callback, delay = 0, ...args) => {
  const id = nextTimerId++;
  activeTimers.set(id, { type: "interval", cancelled: false });
  const runInterval = async () => {
    while (true) {
      await ops.sleep(Math.max(0, delay));
      const timer = activeTimers.get(id);
      if (!timer || timer.cancelled) {
        break;
      }
      callback(...args);
    }
  };
  runInterval();
  return id;
};

globalThis.clearInterval = globalThis.clearTimeout;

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
