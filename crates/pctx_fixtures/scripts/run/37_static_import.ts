// @expect {"success":false,"output":null}
import { x } from "./other.ts";
async function run() {
  return x;
}
