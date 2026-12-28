// QR codes: reading one from wherever a picture comes, and the one that shows.
import { Clipboard, type PasteEvent } from "nsh";
import { FileDialog } from "nsh/desktop";
import { Codes, type Code, type Found } from "app-native";
import { t } from "./i18n";
import { message } from "./kernel";
import { state } from "./state";

const [shownCode, setShownCode] = state<{ title: string; code?: Code; problem?: string } | null>(null);
export { shownCode };

export const closeCode = () => setShownCode(null);

/** Shows the code of a node, or of a subscription, that `made` gives. */
async function show(title: string, made: Promise<Code>) {
  const asked = { title };
  setShownCode(asked);
  const got = await made.then(
    (code) => ({ title, code }),
    (e) => ({ title, problem: message(e) }),
  );
  // It may be closed by now, or show another.
  if (shownCode() === asked) setShownCode(got);
}

export const showNodeCode = (name: string) => void show(name, Codes.ofNode(name));
export const showSubscriptionCode = (id: string, name: string) => void show(name, Codes.ofSubscription(id));

const pathOf = (uri: string) => decodeURIComponent(new URL(uri).pathname);
const bytesOf = async (from: { arrayBuffer(): Promise<ArrayBuffer> }) => new Uint8Array(await from.arrayBuffer());

/** Each gives `null` when there is no picture to read. */
export async function readPasted({ files, uris, text }: PasteEvent): Promise<Found | null> {
  if (files[0]) return Codes.read(await bytesOf(files[0]));
  return uris[0] && !text ? Codes.readFile(pathOf(uris[0])) : null;
}

export const readDropped = async (uris: string[]): Promise<Found | null> =>
  uris[0] ? Codes.readFile(pathOf(uris[0])) : null;

export async function readClipboard(): Promise<Found | null> {
  const picture = await Clipboard.readImage();
  if (!picture) throw new Error(t("codes.nothingCopied"));
  return Codes.read(await bytesOf(await fetch(picture.url)));
}

export async function readPicked(): Promise<Found | null> {
  const name = t("codes.pictures");
  const path = await FileDialog.openFile({
    filters: [{ name, extensions: ["png", "jpg", "jpeg", "heic", "webp", "gif", "bmp", "tiff"] }],
  });
  return path ? Codes.readFile(path) : null;
}
