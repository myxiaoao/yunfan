// The window's content on its own, for tests: the app itself starts hidden in the tray.
import { mount } from "nsh";
import { keepHealthy } from "./health";
import { keepFresh } from "./kernel";
import { Main } from "./Main";
import { open } from "./settings";
import { load } from "./subscriptions";

mount(() => {
  void load();
  void open();
  keepFresh(() => true);
  keepHealthy(500, 50);
  return <Main />;
});
