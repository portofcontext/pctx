// @expect {"success":true,"diagnostics":[],"output":42}
async function run() {
  const n: number = await Ledger.add({ a: 2, b: 40 });
  return n;
}
