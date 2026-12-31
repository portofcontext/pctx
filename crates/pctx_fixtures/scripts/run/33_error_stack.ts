// @expect {"success":false,"output":null,"contains":["TypeError: bad thing","at inner","at outer"]}
function inner() {
  throw new TypeError("bad thing");
}
function outer() {
  inner();
}
async function run() {
  outer();
}
