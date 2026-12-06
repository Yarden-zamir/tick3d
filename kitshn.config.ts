import { defineApp } from "kitshn";

// kitshn v3 (https://kit.yarden-zamir.com): a Compose app on a machine labelled "docker".
// The prod card sits in the Room "circle:everyone", which has a full `view` Wire for `everyone`, so it is public.
// Previews live at tick3d-pr-<n>.yarden-zamir.com in the same Room, so anyone with the link can try one.
export default defineApp({
  compose: {
    file: "compose.yml",
    hostname: "tick3d.yarden-zamir.com",
    runsOn: ["docker"],
  },
  previews: {
    hostname: "tick3d-pr-{pr}.yarden-zamir.com",
    room: "circle:everyone",
  },
});
