// @expect {"success":false,"diagnostics":[{"code":[2322,2345],"line":3,"column":65}]}
async function run() {
  return await invoke({ name: "ledger__add", arguments: { a: 2, b: "40" } });
}
