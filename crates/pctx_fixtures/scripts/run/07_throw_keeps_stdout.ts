// @expect {"success":false,"stdout":"before","contains":["boom"]}
async function run() {
  console.log("before");
  throw new Error("boom");
}
