// @expect {"success":true,"output":["i1","i2","i3","t200","t400"]}
// Gaps are wide because Windows timers tick about every 15.6 ms.
async function run() {
  const order: string[] = [];
  setTimeout(() => order.push("t400"), 400);
  setTimeout(() => order.push("t200"), 200);
  const cancelled = setTimeout(() => order.push("cancelled"), 10);
  clearTimeout(cancelled);
  let ticks = 0;
  const interval = setInterval(() => {
    ticks++;
    order.push(`i${ticks}`);
    if (ticks === 3) clearInterval(interval);
  }, 1);
  await new Promise((resolve) => setTimeout(resolve, 800));
  return order;
}
