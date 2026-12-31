// @expect {"success":true,"output":1,"stdout":"","max_ms":5000}
async function run() {
  const id = setTimeout(() => console.log("should not fire"), 60000);
  clearTimeout(id);
  const iv = setInterval(() => console.log("should not fire either"), 60000);
  clearInterval(iv);
  return 1;
}
