// The switch and the port, where that comes out, and the country it has to stay in.
import { check, setCountry } from "./guard.js";
import { isPort, obstacle, saved, turnOff, turnOn } from "./route.js";

const at = (id) => document.getElementById(id);
const [form, on, port, status, button, only, onlyTitle, guard] = [
  "form", "on", "port", "status", "check", "only", "only-title", "guard",
].map(at);
const places = new Intl.DisplayNames("zh-CN", { type: "region" });
const nameOf = (country) => (country ? places.of(country) : "未知地区");
/** Where the last check came out. */
let country = "";

function say(text, isProblem = false) {
  status.textContent = text;
  status.classList.toggle("problem", isProblem);
}

/** Runs a check, by itself or as part of a change, and shows what came of it. */
async function show(run = check) {
  button.disabled = true;
  say("正在检查…");
  const found = await run().finally(() => (button.disabled = false));
  const chosen = (await saved()).country;
  if (!found) {
    const held = on.checked && chosen ? "网页已停止打开。" : "";
    say(on.checked ? `端口 ${port.value} 不通。${held}请确认云帆在运行，并且添加了这个端口。` : "网络不通。", true);
  } else if (found.isWrong) {
    say(`出口现在是${nameOf(found.country)}，不是${nameOf(chosen)}，网页已停止打开。`, true);
  } else {
    say(`出口 ${found.ip}，${nameOf(found.country)}`);
  }
  country = found?.country ?? "";
  // Of a country that is not known there is nothing to keep to.
  only.hidden = !on.checked || !(chosen || country);
  onlyTitle.textContent = `只从${nameOf(chosen || country)}打开网页`;
  guard.checked = chosen !== "";
}

/** Puts what is chosen to use, and shows where that comes out. */
async function apply() {
  const problem = await obstacle();
  if (on.checked && problem) {
    on.checked = false;
    return say(problem, true);
  }
  try {
    if (on.checked) await turnOn(Number(port.value));
    else await turnOff();
  } catch (error) {
    on.checked = (await saved()).on;
    return say(error.message, true);
  }
  await show();
}

on.addEventListener("change", apply);
guard.addEventListener("change", () => show(() => setCountry(guard.checked ? country : "")));
port.addEventListener("input", () => (port.value = port.value.replace(/\D/g, "")));
port.addEventListener("change", async () => {
  if (!isPort(Number(port.value))) return say("端口应在 1024 到 65535 之间", true);
  if (on.checked) await apply();
  else await chrome.storage.local.set({ port: Number(port.value) });
});
form.addEventListener("submit", (event) => {
  event.preventDefault();
  void show();
});

const now = await saved();
port.value = now.port;
on.checked = now.on;
if (now.on) void show();
