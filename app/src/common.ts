// Well-known services that a rule can be about, and the sets of rules that know their addresses.
import type { SetSource } from "app-native";

const FROM = "https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/sing/geo";
const domains = (name: string): SetSource => ({ name, url: `${FROM}/geosite/${name}.srs` });
/** For apps that connect to addresses they know by heart. */
const addresses = (name: string): SetSource => ({ name: `${name}-ip`, url: `${FROM}/geoip/${name}.srs` });

export const SERVICES: { label: string; sets: SetSource[] }[] = [
  { label: "AI（ChatGPT、Claude、Gemini 等）", sets: [{ ...domains("category-ai-!cn"), name: "ai" }] },
  { label: "YouTube", sets: [domains("youtube")] },
  { label: "Netflix", sets: [domains("netflix"), addresses("netflix")] },
  { label: "Disney+", sets: [domains("disney")] },
  { label: "Spotify", sets: [domains("spotify")] },
  { label: "TikTok", sets: [domains("tiktok")] },
  { label: "Telegram", sets: [domains("telegram"), addresses("telegram")] },
  { label: "Discord", sets: [domains("discord")] },
  { label: "X（Twitter）", sets: [domains("twitter")] },
  { label: "Google", sets: [domains("google")] },
  { label: "GitHub", sets: [domains("github")] },
  { label: "Steam", sets: [domains("steam")] },
];
