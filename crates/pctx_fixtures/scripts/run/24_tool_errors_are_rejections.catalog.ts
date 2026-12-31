// @expect {"success":true,"output":{"settled":["fulfilled","rejected"],"caught":true,"winner":"fast"}}
async function run() {
  const settled = await Promise.allSettled([Ledger.echo({ text: "ok", delay_ms: 10 }), Ledger.fail({})]);
  let caught = false;
  try {
    await Ledger.fail({});
  } catch (e) {
    caught = e instanceof Error && e.message.includes("ledger is closed");
  }
  const winner = await Promise.race([
    Ledger.echo({ text: "slow", delay_ms: 200 }),
    Ledger.echo({ text: "fast", delay_ms: 10 }),
  ]);
  return { settled: settled.map((s) => s.status), caught, winner: winner.text };
}
