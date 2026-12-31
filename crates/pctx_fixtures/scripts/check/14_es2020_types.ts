// @expect {"success":true,"diagnostics":[],"output":"all types work"}
async function run() {
  const str: string = "hello";
  const arr: number[] = [1, 2, 3];
  arr.push(4);
  arr.map((x) => x * 2);
  const obj: Record<string, any> = { key: "value" };
  Object.keys(obj);
  Object.entries(obj);
  await new Promise<number>((resolve) => resolve(42));
  const set = new Set<number>([1]);
  set.has(1);
  set.delete(1);
  const map = new Map<string, number>([["key", 42]]);
  map.get("key");
  const weakObj = {};
  new WeakMap<object, string>().set(weakObj, "value");
  new WeakSet<object>().add(weakObj);
  str.includes("el");
  str.startsWith("he");
  str.repeat(2);
  Number.isNaN(NaN);
  Number.isFinite(42);
  JSON.parse(JSON.stringify({ key: "value" }));
  new RegExp("test").test("test");
  return "all types work";
}
