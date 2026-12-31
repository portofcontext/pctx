// @expect {"success":true,"diagnostics":[],"output":{"greeting":"Hello, Ada","value":"value","items":[1,2,3],"asteroids":3,"promised":42}}
// Each of these is reported by the checker and filtered out, because it runs fine.
function greet(name) {
  return "Hello, " + name;
}
async function run() {
  console.log("console is allowed");
  const promised = await new Promise((resolve) => resolve(42));
  const obj: Record<string, any> = { key: "value" };
  const key = "key";
  const items: Array<number> = [1, 2, 3];
  let asteroids = [];
  for (let i = 0; i < 3; i++) {
    asteroids.push({ x: i });
  }
  return { greeting: greet("Ada"), value: obj[key], items, asteroids: asteroids.length, promised };
}
