// @expect {"success":false,"diagnostics":[],"output":null,"contains":["ReferenceError: undeclaredVariable is not defined"]}
// The checker filters "Cannot find name" (TS2304), so this fails at run time.
async function run() {
  return undeclaredVariable;
}
