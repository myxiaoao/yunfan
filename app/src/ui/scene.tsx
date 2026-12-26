// The picture the app is named after: a boat that sails over the clouds. It says again what the state
// says in words, so it has no name for the screen reader.
import { Image, View } from "nsh";
import { fading } from "./light";
import { drift, RAISE, sway } from "./motion";
import cloudBack from "./scene/cloud-back.svg";
import cloudFront from "./scene/cloud-front.svg";
import foreSail from "./scene/fore-sail.svg";
import furled from "./scene/furled.svg";
import hull from "./scene/hull.svg";
import mainSail from "./scene/main-sail.svg";

const SIZE = {
  /** Over the panel of the sidebar. */
  band: { frame: "h-20 rounded-t-lg", boat: "mb-1 h-16", back: "h-8", front: "h-4.5", scale: 1 },
  /** By itself on a page. */
  large: { frame: "h-44 w-full rounded-t-lg", boat: "mb-3 h-36", back: "h-16", front: "h-9", scale: 1.6 },
};
const CLOUD = "absolute start-0 bottom-0 object-cover object-top tint-background";
const HALO = `bg-[radial-gradient(circle_closest-side,${fading("moon", 55)})]`;
/** A sail set and taken in, from the side of the boat. */
const SAIL = `absolute inset-x-0 top-0 h-[75.8%] w-full origin-bottom ${RAISE}`;
const DOWN = "scale-y-0 opacity-0";
/** The clouds repeat after this, and their pictures hold them twice. */
const CLOUDS = 400;
/** The near ones go by faster. */
const BACK_MS = 100_000;
const FRONT_MS = 50_000;

/** The clouds have the color of the page, and go over into it. `sailing` sets the sails, and the boat
 * goes on while the user is at the window. */
export function Scene(props: { size: keyof typeof SIZE; sailing: boolean }) {
  const size = () => SIZE[props.size];
  const isSailing = () => props.sailing;
  const width = () => CLOUDS * size().scale;
  const back = drift(isSailing, width, BACK_MS);
  const front = drift(isSailing, width, FRONT_MS);
  const heave = sway(isSailing, 1.5, 5000);
  const roll = sway(isSailing, 1.5, 7000);
  return (
    <View
      class={`items-center justify-end overflow-hidden bg-linear-to-b from-sky via-dawn via-55% to-horizon to-90% ${size().frame}`}
    >
      <Image
        src={cloudBack}
        class={`opacity-50 ${CLOUD} ${size().back}`}
        style={{ width: width() * 2, transform: [{ translateX: back }] }}
      />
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
      <Image
        src={cloudFront}
        class={`${CLOUD} ${size().front}`}
        style={{ width: width() * 2, transform: [{ translateX: front }] }}
      />
    </View>
  );
}
