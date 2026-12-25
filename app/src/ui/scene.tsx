// The picture the app is named after: a boat that sails over the clouds. It says again what the state
// says in words, so it has no name for the screen reader.
import { Image, View } from "nsh";
import { RAISE } from "./motion";
import cloudBack from "./scene/cloud-back.svg";
import cloudFront from "./scene/cloud-front.svg";
import furled from "./scene/furled.svg";
import hull from "./scene/hull.svg";
import sails from "./scene/sails.svg";

const SIZE = {
  /** Over the panel of the sidebar. */
  band: { frame: "h-20 rounded-t-lg", boat: "mb-2 h-16", back: "h-8", front: "h-4" },
  /** By itself on a page. */
  large: { frame: "h-44 w-full max-w-md rounded-t-xl", boat: "mb-4 h-36", back: "h-16", front: "h-9" },
};
const CLOUD = "absolute inset-x-0 bottom-0 w-full object-cover object-top tint-background";

/** The clouds have the color of the page, and go over into it. `sailing` sets the sails. */
export function Scene(props: { size: keyof typeof SIZE; sailing: boolean }) {
  const size = () => SIZE[props.size];
  return (
    <View class={`items-center justify-end overflow-hidden bg-linear-to-b from-sky to-horizon ${size().frame}`}>
      <Image src={cloudBack} class={`opacity-50 ${CLOUD} ${size().back}`} />
      <View class={`aspect-[632/768] ${size().boat}`}>
        <View
          class={`absolute top-[10%] left-[57%] aspect-square w-[44%] rounded-full bg-moon ${RAISE} ${props.sailing ? "" : "translate-y-1/2 opacity-0"}`}
        />
        <Image src={hull} class="absolute inset-0 size-full tint-hull" />
        <Image src={furled} class={`absolute inset-0 size-full ${RAISE} ${props.sailing ? "opacity-0" : ""}`} />
        <Image
          src={sails}
          class={`h-[75.8%] w-full origin-bottom ${RAISE} ${props.sailing ? "" : "scale-y-0 opacity-0"}`}
        />
      </View>
      <Image src={cloudFront} class={`${CLOUD} ${size().front}`} />
    </View>
  );
}
