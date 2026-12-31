// @expect {"success":true,"output":[2,4,6,"x"]}
async function run() {
  const sums = await Promise.all([1, 2, 3].map((a) => invoke({ name: "ledger__add", arguments: { a, b: a } })));
  const { text } = await invoke({ name: "ledger__echo", arguments: { text: "x", delay_ms: 20 } });
  return [...sums, text];
}
