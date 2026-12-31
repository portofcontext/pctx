// @expect {"success":true,"output":[2,4,6,"x"]}
async function run() {
  const sums = await Promise.all([1, 2, 3].map((a) => Ledger.add({ a, b: a })));
  const { text } = await Ledger.echo({ text: "x", delay_ms: 20 });
  return [...sums, text];
}
