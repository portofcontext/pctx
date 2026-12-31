// @expect {"success":false,"diagnostics":[{"code":2322,"line":3,"column":9},{"code":2322,"line":4,"column":53},{"code":2322,"line":5,"column":12}]}
async function run() {
  const a: number = "one";
  await invoke({ name: "ledger__echo", arguments: { text: 1 } });
  invoke({ name: "ledger__nope" });
  return a;
}
