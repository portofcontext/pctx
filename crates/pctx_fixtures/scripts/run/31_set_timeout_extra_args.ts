// @expect {"success":true,"output":["a",1]}
async function run() {
  return await new Promise((resolve) => setTimeout((...a: unknown[]) => resolve(a), 0, "a", 1));
}
