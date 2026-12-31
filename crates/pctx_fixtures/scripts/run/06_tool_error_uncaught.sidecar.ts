// @expect {"success":false,"output":null,"contains":["ledger is closed"],"excludes":["unreachable"]}
async function run() {
  await invoke({ name: "ledger__fail", arguments: {} });
  return "unreachable";
}
