// @expect {"success":true,"contains":["caught:","ledger is closed"]}
async function run() {
  try {
    await invoke({ name: "ledger__fail", arguments: {} });
    return "no error";
  } catch (e) {
    return `caught: ${(e as Error).message}`;
  }
}
