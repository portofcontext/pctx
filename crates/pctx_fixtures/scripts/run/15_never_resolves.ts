// @expect {"success":false,"output":null,"stdout":"","contains":["a promise that never settles"],"max_ms":10000}
async function run() {
  await new Promise(() => {});
}
