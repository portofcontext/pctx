// @expect {"success":true,"output":{"green":5,"blue":6,"name":"Red","x":2}}
enum Color {
  Red,
  Green = 5,
  Blue,
}
namespace N {
  export const x = 2;
}
async function run() {
  return { green: Color.Green, blue: Color.Blue, name: Color[Color.Red], x: N.x };
}
