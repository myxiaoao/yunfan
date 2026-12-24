// The window's content on its own, for tests: the app itself starts hidden in the tray.
import { mount } from "nsh";
import { Main } from "./Main";
import { page } from "./navigation";
import { start } from "./start";

mount(() => {
  start(page);
  return <Main />;
});
