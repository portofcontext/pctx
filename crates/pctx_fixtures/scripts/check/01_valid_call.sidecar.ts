// @expect {"success":true,"diagnostics":[],"output":42}
async function run() {
  const n: number = await invoke({ name: "ledger__add", arguments: { a: 2, b: 40 } });
  return n;
}
