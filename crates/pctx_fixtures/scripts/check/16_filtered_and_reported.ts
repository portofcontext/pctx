// @expect {"success":false,"diagnostics":[{"code":2322,"line":4,"column":9}],"stdout":""}
async function run() {
  console.log("console is allowed");
  const x: number = "string";
  return x;
}
