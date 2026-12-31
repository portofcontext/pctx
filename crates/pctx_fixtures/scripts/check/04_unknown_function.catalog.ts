// @expect {"success":false,"diagnostics":[{"code":2339,"line":3,"column":23}]}
async function run() {
  return await Ledger.subtract({ a: 2, b: 1 });
}
