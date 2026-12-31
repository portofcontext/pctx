// @expect {"success":true,"output":["sync","micro","then","t0","t10","t20","t30"]}
async function run() {
  const order: string[] = [];
  setTimeout(() => order.push("t0"), 0);
  queueMicrotask(() => order.push("micro"));
  Promise.resolve().then(() => order.push("then"));
  order.push("sync");
  await new Promise((r) => setTimeout(r, 20));
  setTimeout(() => order.push("t30"), 30);
  setTimeout(() => order.push("t10"), 10);
  setTimeout(() => order.push("t20"), 20);
  await new Promise((r) => setTimeout(r, 80));
  return order;
}
