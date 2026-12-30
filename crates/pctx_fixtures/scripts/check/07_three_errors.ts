// @expect {"success":false,"diagnostics":[{"code":2322,"line":3,"column":9},{"code":[2322,2345],"line":4,"column":23},{"code":2339,"line":5,"column":10}]}
async function run() {
  const a: number = "one";
  await Ledger.echo({ text: 1 });
  Ledger.nope();
  return a;
}
