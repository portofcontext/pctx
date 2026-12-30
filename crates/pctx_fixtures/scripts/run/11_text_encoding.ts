// @expect {"success":true,"output":"hé3"}
async function run() {
  const bytes = new TextEncoder().encode("hé");
  return new TextDecoder().decode(bytes) + bytes.length;
}
