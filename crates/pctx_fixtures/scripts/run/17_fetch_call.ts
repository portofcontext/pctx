// @expect {"success":false,"output":null,"contains":["ReferenceError: fetch is not defined"]}
async function run() {
  const res = await fetch("https://example.com");
  return { res };
}
