// @expect {"success":false,"output":null,"contains":["loop iteration limit"],"excludes":["unreachable"]}
async function run() {
  while (true) {}
  return "unreachable";
}
