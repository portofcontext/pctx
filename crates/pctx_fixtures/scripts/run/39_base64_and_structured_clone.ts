// @expect {"success":true,"output":{"encoded":"aGVsbG8=","decoded":"hello","invalid":"InvalidCharacterError","deep":true,"date":true,"map":true}}
async function run() {
  const encoded = btoa("hello");
  let invalid = "";
  try {
    atob("%%%");
  } catch (e) {
    // Boa throws a string here, not a DOMException.
    invalid = String(e).split(":")[0];
  }
  const original = { when: new Date(0), tags: new Map([["a", 1]]), nested: { n: 1 } };
  const copy = structuredClone(original);
  copy.nested.n = 2;
  return {
    encoded,
    decoded: atob(encoded),
    invalid,
    deep: original.nested.n === 1,
    date: copy.when instanceof Date && copy.when.getTime() === 0,
    map: copy.tags instanceof Map && copy.tags.get("a") === 1,
  };
}
