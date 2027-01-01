// What people know by a port: the usual one of a service, where no other is as well known for it.
import { t, type TranslationKey } from "./i18n";

type Named = [port: number, name: string | { key: TranslationKey }];
const DEV: Named[1] = { key: "portNames.devServer" };
const FILES: Named[1] = { key: "portNames.files" };
const SCREEN: Named[1] = { key: "portNames.screen" };
const FAST_SCREEN: Named[1] = { key: "portNames.fastScreen" };

/** Those a user may want to open, by what they are for. Not the ones that need more than one port. */
export const KINDS: { title: TranslationKey; ports: Named[] }[] = [
  {
    title: "portNames.agents",
    ports: [
      [6767, "Paseo"],
      [6768, "Orca"],
      [3773, "T3 Code"],
      [4096, "OpenCode"],
      [18789, "OpenClaw"],
      [4020, "VibeTunnel"],
      [7681, "ttyd"],
      [8082, "Zellij"],
    ],
  },
  {
    title: "portNames.remote",
    ports: [
      [22, "SSH"],
      [5900, SCREEN],
      [445, FILES],
      [21118, "RustDesk"],
      [21119, "RustDesk"],
      [7070, "AnyDesk"],
      [6080, "noVNC"],
      [53317, "LocalSend"],
    ],
  },
  {
    title: "portNames.development",
    ports: [
      [3000, DEV],
      [8000, DEV],
      [8080, DEV],
      [5173, "Vite"],
      [4200, "Angular"],
      [4321, "Astro"],
      [6006, "Storybook"],
      [8081, "Metro"],
      [8888, "Jupyter"],
      [8501, "Streamlit"],
      [8025, "Mailpit"],
      [80, "HTTP"],
      [443, "HTTPS"],
    ],
  },
  {
    title: "portNames.models",
    ports: [
      [11434, "Ollama"],
      [1234, "LM Studio"],
      [8188, "ComfyUI"],
      [7860, "Gradio"],
    ],
  },
  {
    title: "portNames.data",
    ports: [
      [3306, "MySQL"],
      [5432, "PostgreSQL"],
      [6379, "Redis"],
      [27017, "MongoDB"],
      [1433, "SQL Server"],
      [9200, "Elasticsearch"],
      [6333, "Qdrant"],
      [5672, "RabbitMQ"],
      [9092, "Kafka"],
    ],
  },
  {
    title: "portNames.home",
    ports: [
      [32400, "Plex"],
      [8096, "Jellyfin"],
      [2283, "Immich"],
      [8123, "Home Assistant"],
      [5678, "n8n"],
      [5244, "AList"],
      [8384, "Syncthing"],
      [9091, "Transmission"],
      [9443, "Portainer"],
      [25565, "Minecraft"],
    ],
  },
];

/** Others that a device may ask for. The screen of a Mac has some for UDP beside its own. */
const MORE: Named[] = [
  [21, "FTP"],
  [53, "DNS"],
  [139, FILES],
  [548, FILES],
  [873, "rsync"],
  [2049, "NFS"],
  [3283, { key: "portNames.remoteDesktop" }],
  [3389, "RDP"],
  [5000, "AirPlay"],
  [5901, FAST_SCREEN],
  [5902, FAST_SCREEN],
  [5938, "TeamViewer"],
  [7000, "AirPlay"],
  [22000, "Syncthing"],
  [47984, "Sunshine"],
  [47989, "Sunshine"],
  [47990, "Sunshine"],
  [48010, "Sunshine"],
];

export const OFFERED = KINDS.flatMap((kind) => kind.ports.map(([port]) => port));
const NAMES = new Map([...KINDS.flatMap((kind) => kind.ports), ...MORE]);

/** What it is for, or empty. */
export function serviceOf(port: number): string {
  const name = NAMES.get(port) ?? "";
  return typeof name === "string" ? name : t(name.key);
}

/** The service it is one of several ports of, by its name, or empty. Servers for development have no more in common
 * than that name. */
export const familyOf = (port: number) => (NAMES.get(port) === DEV ? "" : serviceOf(port));

/** What to know of a port that is open to the Tailscale network, or empty. A Mac sends the picture of the
 * high-performance mode to where the connection comes from, and by way of the kernel that is this Mac itself. */
export function aboutOpen(port: number): string {
  const name = NAMES.get(port);
  if (name === FAST_SCREEN) return t("portNames.fastScreenOpen");
  return name === SCREEN ? t("portNames.screenOpen") : "";
}

/** A port with what it is for, when that is known. */
export const portName = (port: number) =>
  serviceOf(port) ? t("portNames.portOf", { port, service: serviceOf(port) }) : String(port);
