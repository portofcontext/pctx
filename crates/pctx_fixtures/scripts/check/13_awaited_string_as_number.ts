// @expect {"success":false,"diagnostics":[{"code":2345,"line":10,"column":17}]}
async function getString(): Promise<string> {
  return "hello";
}
function processNumber(value: number): void {
  console.log(value);
}
async function run() {
  const result = await getString();
  processNumber(result);
}
