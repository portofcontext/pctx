// @expect {"success":true,"output":{"bytes":18,"roundtrip":true,"env":"object","platform":"linux"}}
async function run() {
  const text = "héllo 😀 中文";
  const bytes = new TextEncoder().encode(text);
  const back = new TextDecoder().decode(bytes);
  return {
    bytes: bytes.length,
    roundtrip: back === text,
    env: typeof process.env,
    platform: process.platform,
  };
}
