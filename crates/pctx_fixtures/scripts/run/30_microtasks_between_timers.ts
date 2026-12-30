// @expect {"success":true,"output":["a","a-micro","b"]}
async function run() {
  const order: string[] = [];
  setTimeout(() => {
    order.push("a");
    Promise.resolve().then(() => order.push("a-micro"));
  }, 5);
  setTimeout(() => order.push("b"), 5);
  await new Promise((r) => setTimeout(r, 30));
  return order;
}
