// @expect {"success":true,"output":{"a":[1,{"b":"c"}],"d":null,"e":true}}
async function run() {
  return { a: [1, { b: "c" }], d: null, e: true };
}
