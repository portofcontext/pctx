// @expect {"success":true,"contains":["caught:","ledger is closed"]}
async function run() {
  try {
    await Ledger.fail({});
    return "no error";
  } catch (e) {
    return `caught: ${(e as Error).message}`;
  }
}
