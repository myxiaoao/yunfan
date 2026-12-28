// The picture the app is named after: a boat that sails over the clouds. It says again what the state
// says in words, so it has no name for the screen reader.
import { Image, signal, View, type JSX, type ViewRef } from "nsh";
import { Clipped } from "./clipped";
import { Label } from "./label";
import { fading } from "./light";
import { drift, RAISE, sway } from "./motion";
import { inSight } from "./sight";
import cloudBack from "./scene/cloud-back.svg";
import cloudFront from "./scene/cloud-front.svg";
import foreSail from "./scene/fore-sail.svg";
import furled from "./scene/furled.svg";
import hull from "./scene/hull.svg";
import mainSail from "./scene/main-sail.svg";
import spout from "./scene/spout.svg";
import water from "./scene/water.svg";
import whale from "./scene/whale.svg";
import whaleFace from "./scene/whale-face.svg";

const SIZE = {
  /** Across the top of a card, with words over its start: the boat keeps to the end. */
  wide: { frame: "h-44 items-end pe-[16%]", boat: "mb-3 h-36", copies: 3 },
  /** By itself on a page. */
  large: { frame: "h-44 items-center", boat: "mb-3 h-36", copies: 1 },
};
const HALO = `bg-[radial-gradient(circle_closest-side,${fading("moon", 55)})]`;
/** A sail set and taken in, from the side of the boat. */
const SAIL = `absolute inset-x-0 top-0 h-[75.8%] w-full origin-bottom ${RAISE}`;
const DOWN = "scale-y-0 opacity-0";
/** Dark enough under words for them to be read over the lightest part of the sky. The clouds are before it. */
const SHADE = `bg-[linear-gradient(to_right,${fading("deep", 78)})]`;
/** The clouds repeat after this, and their pictures hold them twice. */
const CLOUDS = 640;
/** Each picture goes on a little under the next: as they go by, the edges would let what is behind show between. */
const LAP = 8;
/** The near ones go by faster. */
const BACK_MS = 100_000;
const FRONT_MS = 50_000;
/** How far the whale comes up and goes down, in points, and how much it leans as it does, in degrees. */
const DIVE = 4;
const DIVE_MS = 13_000;
const SWIM_MS = 60_000;

/** The clouds have the color of the page, and go over into it. `sailing` sets the sails, and the boat
 * goes on while it can be seen. */
export function Scene(props: { size: keyof typeof SIZE; sailing: boolean }) {
  const size = () => SIZE[props.size];
  const view = signal<ViewRef>();
  const isSeen = inSight(view);
  const isSailing = () => props.sailing && isSeen();
  const back = drift(isSailing, () => CLOUDS, BACK_MS);
  const front = drift(isSailing, () => CLOUDS, FRONT_MS);
  const heave = sway(isSailing, 1.5, 5000);
  const roll = sway(isSailing, 1.5, 7000);
  return (
    <View
      ref={view}
      class={`w-full justify-end overflow-hidden rounded-t-2xl bg-linear-to-b from-sky via-dawn via-55% to-horizon to-90% ${size().frame}`}
    >
      <If when={props.size === "wide"}>
        <View class={`absolute inset-0 ${SHADE}`} />
      </If>
      <Clouds src={cloudBack} x={back} copies={size().copies} class="h-16 opacity-50" />
      <If when={props.size === "wide"}>
        <Whale sailing={props.sailing} moving={isSailing()} />
      </If>
      <View class={`aspect-[632/768] ${size().boat}`}>
        <View
          class={`absolute top-[10%] left-[57%] aspect-square w-[44%] ${RAISE} ${props.sailing ? "delay-300" : "translate-y-1/2 opacity-0"}`}
        >
          <View class={`absolute inset-[-90%] ${HALO}`} />
          <View class="absolute inset-0 rounded-full bg-moon" />
        </View>
        <View class="flex-1 origin-bottom" style={{ transform: [{ translateY: heave }, { rotate: roll }] }}>
          <Image src={hull} class="absolute inset-0 size-full tint-hull" />
          <Image src={furled} class={`absolute inset-0 size-full ${RAISE} ${props.sailing ? "opacity-0" : ""}`} />
          <Image src={mainSail} class={`${SAIL} ${props.sailing ? "" : DOWN}`} />
          <Image src={foreSail} class={`${SAIL} ${props.sailing ? "delay-150" : DOWN}`} />
        </View>
      </View>
      <Clouds src={cloudFront} x={front} copies={size().copies} class="h-9" />
    </View>
  );
}

/** A row of clouds, in as many pictures as reach across, that goes by as one. */
function Clouds(props: { src: typeof cloudBack; x: ReturnType<typeof drift>; copies: number; class: string }) {
  return (
    <View
      class={`absolute start-0 bottom-0 ${props.class}`}
      style={{ width: CLOUDS * 2 * props.copies, transform: [{ translateX: props.x }] }}
    >
      <Each of={Array.from({ length: props.copies }, (_, i) => i)}>
        {(i) => (
          <Image
            src={props.src}
            class="absolute top-0 h-full object-cover object-top tint-background"
            style={{ left: CLOUDS * 2 * i(), width: CLOUDS * 2 + LAP }}
          />
        )}
      </Each>
    </View>
  );
}

/** It swims in the clouds while the boat sails, and is gone below them otherwise. At its highest it blows. It keeps
 * clear of the words above and of the boat, also in the smallest window. */
function Whale(props: { sailing: boolean; moving: boolean }) {
  const swim = sway(() => props.moving, 16, SWIM_MS);
  const dive = sway(() => props.moving, DIVE, DIVE_MS);
  const blow = dive.interpolate({ inputRange: [-DIVE, 0], outputRange: [1, 0] });
  return (
    <View
      class={`absolute start-[34%] bottom-1 aspect-[240/140] w-48 ${RAISE} ${props.sailing ? "delay-300" : "translate-y-full"}`}
    >
      <View class="flex-1" style={{ transform: [{ translateX: swim }, { translateY: dive }, { rotate: dive }] }}>
        <Image src={whale} class="absolute inset-0 size-full tint-whale" />
        <Image src={whaleFace} class="absolute inset-0 size-full" />
        <Image src={spout} class="absolute inset-0 size-full" style={{ opacity: blow }} />
      </View>
    </View>
  );
}

/** The top of a card: the sky the boat sails under, with what a page says before all else written in it. The
 * clouds go over into what is below. */
export function Voyage(props: {
  title: string;
  detail: string;
  sailing: boolean;
  testID?: string;
  children?: JSX.Element;
}) {
  return (
    <View>
      <Scene size="wide" sailing={props.sailing} />
      <View class="absolute inset-0 max-w-[66%] gap-1 p-4">
        <Clipped testID={props.testID} kind="display" tone="onPicture" text={props.title} />
        <Label kind="detail" tone="onPicture">
          {props.detail}
        </Label>
        <View class="flex-row gap-2 pt-2">{props.children}</View>
      </View>
    </View>
  );
}

/** Water in a card, as high as the `share` that is left of something, behind what the card says of it. */
export function Water(props: { share: number; short: boolean }) {
  return (
    <View class="absolute inset-0 justify-end overflow-hidden rounded-2xl" style={{ pointerEvents: "none" }}>
      <View class={`min-h-5 ${RAISE}`} style={{ height: `${Math.min(1, Math.max(0, props.share)) * 100}%` }}>
        <Image src={water} class={`h-5 w-full object-fill ${props.short ? "tint-warning/20" : "tint-primary/15"}`} />
        <View
          class={`flex-1 bg-linear-to-b ${props.short ? "from-warning/20 to-warning/10" : "from-primary/15 to-primary/5"}`}
        />
      </View>
    </View>
  );
}
