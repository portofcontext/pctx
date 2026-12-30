// @expect {"success":false,"output":null,"stdout":"","contains":["a promise that never settles"]}
async function run() {
  await new Promise(() => {});
}
