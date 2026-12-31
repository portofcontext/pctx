// @expect {"success":true,"output":{"invalid":"h�i","utf16":"Hi","unsupported":"RangeError","big":16000000}}
async function run() {
  const invalid = new TextDecoder().decode(new Uint8Array([0x68, 0xff, 0x69]));
  const utf16 = new TextDecoder("utf-16le").decode(new Uint8Array([72, 0, 105, 0]));
  let unsupported = "";
  try {
    new TextDecoder("latin2");
  } catch (e) {
    unsupported = (e as Error).name;
  }
  const big = new TextEncoder().encode("a".repeat(4_000).repeat(4_000)).length;
  return { invalid, utf16, unsupported, big };
}
