# Yunfan · Fixed Route

English · [简体中文](README.md)

An extension for Chromium browsers (Chrome, Edge, Arc, Dia and others, version 116 or later). It keeps the current browser profile on one port of Yunfan, so different profiles can use different nodes.

## Installation

1. Add a port in Yunfan under “Settings → Ports & Sharing → Ports with a fixed route”, and choose its route.
2. Choose “Browser Extension…”. Finder shows the `extension` folder.
3. On the extensions page of the browser, turn on developer mode, choose “Load unpacked” and select this folder.
4. Click the icon of the extension, enter the port and turn on the switch. It shows the actual exit of web pages.
5. For accounts that are sensitive to the region, also turn on “Only open pages from …”.

Each profile needs its own installation and settings. After Yunfan is updated, the extension is updated when the browser restarts.

## What it does

- It only changes the proxy of this profile, not that of the system or of other profiles. Turning it off or removing it restores what was there.
- When the port is not open, pages fail to load. They never take another route.
- Addresses of this Mac and of the local network do not use the proxy.
- While it is on, WebRTC is limited, so that calls in web pages do not bypass the proxy and reveal your real address.
- With “Only open pages from …”, all pages are blocked until the country of the exit is right. This is checked each time the browser starts and every minute after that. When the exit changes or cannot be found, pages stop opening and the icon shows “Off”. Tabs that were held back open again once it is right. A change between two checks is noticed after a minute at most.
- The exit comes from `www.cloudflare.com/cdn-cgi/trace`: when you open the popup while it is on, turn it on or off, change the port or choose “Check Route”, and at each check while pages are limited to a country. Without that limit, nothing is asked when the browser starts. The extension does not read web pages and collects no data.
- The `webNavigation` permission is only used to know which tabs were held back, to open them again.

## Tests

```bash
node --test extension
```
