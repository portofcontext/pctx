// @expect {"success":false,"diagnostics":[{"code":[2322,2345],"line":3,"column":35}]}
async function run() {
  return await Ledger.add({ a: 2, b: "40" });
}
