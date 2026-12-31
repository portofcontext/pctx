// @expect {"success":true,"output":{"absent":["undefined","undefined","undefined","undefined","undefined"],"present":["function","function","function","function","function","function","function","function","object"]}}
async function run() {
  const g = globalThis as any;
  return {
    absent: [typeof g.fetch, typeof g.Deno, typeof g.require, typeof g.Buffer, typeof g.__ops],
    present: [
      typeof g.invokeInternal,
      typeof g.setTimeout,
      typeof g.clearTimeout,
      typeof g.setInterval,
      typeof g.clearInterval,
      typeof g.queueMicrotask,
      typeof g.TextEncoder,
      typeof g.TextDecoder,
      typeof g.process,
    ],
  };
}
