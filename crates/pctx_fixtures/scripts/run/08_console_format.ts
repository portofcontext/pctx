// @expect {"success":true,"output":null,"stdout":"str 1 true\n{\"a\":1,\"b\":[1,2]}\nnull undefined\ninfo\ndebug\nemoji 😀 é 中文","stderr":"warn\nerror {\"e\":\"😀\"}"}
async function run() {
  console.log("str", 1, true);
  console.log({ a: 1, b: [1, 2] });
  console.log(null, undefined);
  console.info("info");
  console.debug("debug");
  console.warn("warn");
  console.error("error", { e: "😀" });
  console.log("emoji 😀 é 中文");
}
