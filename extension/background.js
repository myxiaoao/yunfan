// The browser keeps the way over a restart, but not the mark on the button.
import { mark } from "./route.js";

chrome.runtime.onStartup.addListener(mark);
chrome.runtime.onInstalled.addListener(mark);
