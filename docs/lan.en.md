# LAN devices

English · [简体中文](lan.md)

> Experimental. This may still change.

“Settings → Ports & Sharing → LAN devices” lets phones, TVs and game consoles use the proxy of this Mac. It is off by default.

Once it is on, every device in the same network can use it. Only turn it on in networks you trust, and turn it off on public Wi-Fi.

## Sharing the proxy port

On the other device, set the HTTP proxy in its Wi-Fi settings to the address and port shown on the page. Only apps that follow this setting use the proxy.

“Proxy password” asks for a user name and a password. Apps on this Mac are not affected. The Wi-Fi settings of Android have no field for a proxy password, and devices that use the gateway are not asked.

## Acting as a gateway

This is for devices that cannot be given a proxy. Both TCP and UDP follow Yunfan’s rules. TUN mode has to be on.

1. Choose “Act as gateway” and enter an administrator password, so that the system passes on the traffic of other devices.
2. On the other device, set IPv4 to manual as shown under “Set up a device”: keep its present IP, enter the address of this Mac as **both the router (gateway) and the DNS server**, and remove any second DNS server.
3. Open any web page on the device. The page in Yunfan then shows it as connected.

“Gateway status” checks the kernel, the forwarding of the system and DNS, and tells you whether the IP of this Mac may change and whether it uses Wi-Fi.

Good to know:

- Only IPv4 is supported, and “Block IPv6” only works for this Mac. IPv6 traffic of devices does not go through Yunfan, but out directly. When this Mac has an IPv6 address from the network, “Gateway status” says so; turn off IPv6 on the devices or the router then.
- When this Mac sleeps or changes networks, these devices are offline. Set them back to automatic when you do not need this for a while.
- **When the kernel stops, they are not cut off completely.** They cannot look up names, so most apps do not work; but the system still forwards, and an app that connects to an IP address goes out by the router directly, without a node. If you cannot accept that, set “LAN devices” to “Off” before you stop the kernel.
- “Keep this Mac awake” is on by default: a gateway on power does not go to sleep by itself, though its display does. This does not work on battery, and closing the lid still puts it to sleep.
- It is best to give this Mac a fixed IP on the router. When the address changes, a notification tells you the new one to enter on the devices.
- Setting it back to “Off” needs the password again, and restores the setting of the system. Forwarding also ends when the Mac restarts; the page then has “Turn On Again…”.
- Connections from addresses that are not private are always refused.
- Devices cannot use the proxy or the gateway to reach services of this Mac itself, such as `127.0.0.1:8080`, which is only open to this Mac, or a domain that leads there. There is one exception: while you have a policy group set to “Direct” by hand, Yunfan only blocks connections that name such an address, and not domains that lead to one.
- Nothing has to be changed on the router.
- The gateway cannot be turned on while something else uses port 53, for example Internet Sharing of macOS.

## A route for a single device

While sharing is on, devices that used the proxy or the gateway are listed under “Connections → Devices”. You can name a device, see its traffic of today and its connections, and send its traffic to a policy group, directly or nowhere, whatever the other rules and the mode say. Addresses in the local network are still reached.

Two kinds of rules still apply to such devices: those that block, and those that lead to a policy group with “Never go direct”. With a TV set to direct, for example, ads stay blocked, and AI still only uses the locked nodes.

- Devices are recognized by their MAC address, also after their IP changes. Without one, they are recognized by their IP: macOS does not give MAC addresses to apps without the Local Network permission, which Yunfan does not ask for at present. In that case, give the device a fixed IP on the router.
- Phones often use a random Wi-Fi MAC address, which usually stays the same within a network. After it changes, the phone counts as a new device.
- This is routing, not protection: a device can change its MAC address.
- Devices without a name or a route are no longer listed after 7 days without a sign of them. Traffic is counted by IP, and starts over when a device gets another one.
- Changing a route reloads the kernel, which closes connections.
