// @expect {"success":true,"output":{"settled":["fulfilled","rejected"],"caught":true,"winner":"fast"}}
async function run() {
  const settled = await Promise.allSettled([invoke({ name: "ledger__echo", arguments: { text: "ok", delay_ms: 10 } }), invoke({ name: "ledger__fail", arguments: {} })]);
  let caught = false;
  try {
    await invoke({ name: "ledger__fail", arguments: {} });
  } catch (e) {
    caught = e instanceof Error && e.message.includes("ledger is closed");
  }
  const winner = await Promise.race([
    invoke({ name: "ledger__echo", arguments: { text: "slow", delay_ms: 200 } }),
    invoke({ name: "ledger__echo", arguments: { text: "fast", delay_ms: 10 } }),
  ]);
  return { settled: settled.map((s) => s.status), caught, winner: winner.text };
}
