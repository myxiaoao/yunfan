// The switch and the port, and where that comes out.
import { exit, isPort, obstacle, saved, turnOff, turnOn } from "./route.js";

const at = (id) => document.getElementById(id);
const [form, on, port, status, button] = ["form", "on", "port", "status", "check"].map(at);
const places = new Intl.DisplayNames("zh-CN", { type: "region" });

function say(text, isProblem = false) {
  status.textContent = text;
  status.classList.toggle("problem", isProblem);
}

async function check() {
  button.disabled = true;
  say("正在检查…");
  try {
    const { ip, country } = await exit();
    say(`出口 ${ip}${country ? `，${places.of(country)}` : ""}`);
  } catch {
    say(on.checked ? `端口 ${port.value} 不通。请确认云帆在运行，并且添加了这个端口。` : "网络不通。", true);
  } finally {
    button.disabled = false;
  }
}

/** Puts what is chosen to use; whether it could. */
async function apply() {
  const problem = await obstacle();
  if (on.checked && problem) {
    on.checked = false;
    say(problem, true);
    return false;
  }
  try {
    if (on.checked) await turnOn(Number(port.value));
    else await turnOff();
    return true;
  } catch (error) {
    on.checked = (await saved()).on;
    say(error.message, true);
    return false;
  }
}

on.addEventListener("change", async () => (await apply()) && check());
port.addEventListener("input", () => (port.value = port.value.replace(/\D/g, "")));
port.addEventListener("change", async () => {
  if (!isPort(Number(port.value))) return say("端口应在 1024 到 65535 之间", true);
  if (on.checked) (await apply()) && check();
  else await chrome.storage.local.set({ port: Number(port.value) });
});
form.addEventListener("submit", (event) => {
  event.preventDefault();
  void check();
});

const now = await saved();
port.value = now.port;
on.checked = now.on;
if (now.on) void check();
