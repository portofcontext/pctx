// @expect {"success":true,"output":["after-call","microtask","queueMicrotask","tool-resolved","after-await"]}
async function run() {
  const order: string[] = [];
  const p = invoke({ name: "ledger__add", arguments: { a: 1, b: 2 } }).then(() => order.push("tool-resolved"));
  order.push("after-call");
  Promise.resolve().then(() => order.push("microtask"));
  queueMicrotask(() => order.push("queueMicrotask"));
  await p;
  order.push("after-await");
  return order;
}
