// @expect {"success":false,"diagnostics":[{"code":2322,"line":3,"column":25}]}
async function run() {
  return await invoke({ name: "ledger__subtract", arguments: { a: 2, b: 1 } });
}
