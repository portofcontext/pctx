// @expect {"success":false,"diagnostics":[{"code":[2345,2741],"line":3}]}
async function run() {
  return await invoke({ name: "ledger__add", arguments: { a: 2 } });
}
