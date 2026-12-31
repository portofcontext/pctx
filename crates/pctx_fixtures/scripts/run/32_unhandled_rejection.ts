// @expect {"success":false,"output":null,"contains":["boom"]}
async function run() {
  Promise.reject(new Error("boom"));
  return 1;
}
