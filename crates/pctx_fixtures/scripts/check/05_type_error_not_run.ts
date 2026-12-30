// @expect {"success":false,"diagnostics":[{"code":2322,"line":4,"column":9}],"stdout":"","excludes":["ran"]}
async function run() {
  console.log("ran");
  const n: number = "not a number";
  return n;
}
