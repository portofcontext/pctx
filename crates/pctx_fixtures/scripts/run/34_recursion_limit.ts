// @expect {"success":false,"output":null}
// Boa's recursion limit stops the run; unlike a RangeError it can't be caught.
// Inside run() the error is an internal dump ("async modules cannot directly throw: JsError
// {...}"), not the message pctx_executor's top-level test checks, so only failure is checked.
function recurse(n: number): number {
  return recurse(n + 1) + 1;
}
async function run() {
  try {
    recurse(0);
  } catch (e) {
    return "caught";
  }
}
