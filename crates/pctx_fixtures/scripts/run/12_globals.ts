// @expect {"success":true,"output":{"absent":["undefined","undefined","undefined","undefined"],"present":["function","function","function","function","function","function","function"]}}
async function run() {
  const g = globalThis as any;
  return {
    absent: [typeof g.fetch, typeof g.Deno, typeof g.require, typeof g.Buffer],
    present: [
      typeof g.invokeInternal,
      typeof g.setTimeout,
      typeof g.clearTimeout,
      typeof g.setInterval,
      typeof g.clearInterval,
      typeof g.TextEncoder,
      typeof g.TextDecoder,
    ],
  };
}
