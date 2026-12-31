// @expect {"success":true,"output":["t10","t20","t30"]}
async function run() {
  const order: string[] = [];
  setTimeout(() => order.push("t30"), 30);
  setTimeout(() => order.push("t10"), 10);
  setTimeout(() => order.push("t20"), 20);
  // Let the timers start, then block past every deadline so all three are due at once.
  await new Promise((r) => setTimeout(r, 0));
  const end = Date.now() + 100;
  while (Date.now() < end) {}
  await new Promise((r) => setTimeout(r, 40));
  return order;
}
