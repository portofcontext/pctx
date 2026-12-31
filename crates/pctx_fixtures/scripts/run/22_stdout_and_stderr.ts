// @expect {"success":true,"output":"done","stdout":"Standard output\nLine 1\nLine 2\nLine 3\nMore output","stderr":"Standard error"}
async function run() {
  console.log("Standard output");
  console.error("Standard error");
  for (let i = 1; i <= 3; i++) {
    console.log(`Line ${i}`);
  }
  console.log("More output");
  return "done";
}
