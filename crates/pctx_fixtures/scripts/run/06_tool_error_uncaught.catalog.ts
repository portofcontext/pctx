// @expect {"success":false,"output":null,"contains":["ledger is closed"],"excludes":["unreachable"]}
async function run() {
  await Ledger.fail({});
  return "unreachable";
}
