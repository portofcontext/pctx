// @expect {"success":false,"stdout":"","diagnostics":[{"code":1435,"line":3,"column":3}]}
async function run() {
  onst x = 5;
  return x;
}
