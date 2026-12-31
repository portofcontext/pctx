// @expect {"success":false,"stdout":"","diagnostics":[{"code":1005}]}
// The error is reported at the end of the code pctx appends to the script, so no line is checked.
async function run() {
  return 42;
