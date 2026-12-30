// @expect {"success":false,"contains":["module resolution is disabled"],"excludes":["\"object\""]}
async function run() {
  const spec: string = "node:fs";
  const m = await import(spec);
  return typeof m;
}
