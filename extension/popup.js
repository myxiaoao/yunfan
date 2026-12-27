// The switch and the port, where that comes out, and the country it has to stay in.
import { check, goThrough, setCountry } from "./guard.js";
import { isPort, obstacle, saved, say, turnOff } from "./route.js";

const at = (id) => document.getElementById(id);
const [form, on, port, status, button, only, onlyTitle, guard] = [
  "form", "on", "port", "status", "check", "only", "only-title", "guard",
].map(at);
document.documentElement.lang = say("language");
for (const part of document.querySelectorAll("[data-text]")) part.textContent = say(part.dataset.text);
const places = new Intl.DisplayNames(say("language"), { type: "region" });
const nameOf = (country) => (country ? places.of(country) : say("unknown"));
/** Where the last check came out. */
let country = "";

function tell(text, isProblem = false) {
  status.textContent = text;
  status.classList.toggle("problem", isProblem);
}

/** Runs a check, by itself or as part of a change, and shows what came of it. */
async function show(run = check) {
  button.disabled = true;
  tell(say("checking"));
  const found = await run().finally(() => (button.disabled = false));
  const chosen = (await saved()).country;
  if (!found) {
    const held = on.checked && chosen ? say("held") : "";
    tell(on.checked ? say("noPort", port.value, held) : say("noNetwork"), true);
  } else if (found.isWrong) {
    tell(say("wrong", nameOf(found.country), nameOf(chosen)), true);
  } else {
    tell(say("exit", found.ip, nameOf(found.country)));
  }
  country = found?.country ?? "";
  // Of a country that is not known there is nothing to keep to.
  only.hidden = !on.checked || !(chosen || country);
  onlyTitle.textContent = say("only", nameOf(chosen || country));
  guard.checked = chosen !== "";
}

/** Puts what is chosen to use, and shows where that comes out. */
async function apply() {
  const problem = await obstacle();
  if (on.checked && problem) {
    on.checked = false;
    return tell(problem, true);
  }
  try {
    if (on.checked) await goThrough(Number(port.value));
    else await turnOff();
  } catch (error) {
    on.checked = (await saved()).on;
    return tell(error.message, true);
  }
  await show();
}

on.addEventListener("change", apply);
guard.addEventListener("change", () => show(() => setCountry(guard.checked ? country : "")));
port.addEventListener("input", () => (port.value = port.value.replace(/\D/g, "")));
port.addEventListener("change", async () => {
  if (!isPort(Number(port.value))) return tell(say("badPort"), true);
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
