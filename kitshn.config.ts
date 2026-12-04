import { defineApp } from "kitshn";

// kitshn v3 (https://kit.yarden-zamir.com): a Compose app on a machine labelled "docker", public like before.
// Previews live at tick3d-pr-<n>.yarden-zamir.com and are public too, so anyone with the link can try one.
export default defineApp({
  compose: {
    file: "compose.yml",
    hostname: "tick3d.yarden-zamir.com",
    runsOn: ["docker"],
  },
  previews: {
    hostname: "tick3d-pr-{pr}.yarden-zamir.com",
    public: true,
  },
});
