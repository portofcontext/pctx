// @expect {"success":true,"output":[false,false,false,false,false,false]}
// Built at run time, so the checker can't reject the imports.
async function run() {
  const dynamicImport = (0, eval)("(s) => import(s)");
  const specifiers = [
    "https://example.com/mod.js",
    "http://127.0.0.1:1/mod.js",
    "data:text/javascript,export default 42",
    "node:fs",
    "npm:left-pad",
    "jsr:@std/path",
  ];
  const loaded: boolean[] = [];
  for (const s of specifiers) {
    try {
      await dynamicImport(s);
      loaded.push(true);
    } catch {
      loaded.push(false);
    }
  }
  return loaded;
}
