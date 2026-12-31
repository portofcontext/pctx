// @expect {"success":false,"diagnostics":[{"code":[2345,2741],"line":3}]}
async function run() {
  return await Ledger.add({ a: 2 });
}
