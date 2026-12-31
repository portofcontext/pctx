// @expect {"success":false,"diagnostics":[{"code":2322,"line":6,"column":9}]}
function greet(name: string): string {
  return name;
}
async function run() {
  const result: number = greet("Alice");
  return result;
}
