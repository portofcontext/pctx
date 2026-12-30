// @expect {"success":true,"output":"ok"}
async function run() {
  const order: string[] = [];
  const t = setInterval(() => order.push("tick"), 5);
  await new Promise((r) => setTimeout(r, 30));
  clearInterval(t);
  setTimeout(() => order.push("cancelled"), 0);
  order.push("done");
  return order.includes("tick") && order[order.length - 1] === "done" ? "ok" : order;
}
