import { action, compose, defineApp, param } from "kitshn";

// kitshn v3: a Compose app on a machine labelled "docker".
// The prod card sits in the Room "circle:everyone", which has a full `view` Wire for `everyone`, so it is public.
// Previews live at tick3d-pr-<n>.<zone> in the same Room, so anyone with the link can try one.
export default defineApp(
  compose({
    previews: { suggest: { room: "circle:everyone" } },
    backup: { service: "api", dump: ["tick3d-server", "sessions", "save"] },
    actions: {
      sessions: action({
        title: "Save or verify the session recovery copy",
        level: "control",
        service: "api",
        params: { mode: param.oneOf(["save", "verify"]) },
        run: ({ mode }) => ["tick3d-server", "sessions", `${mode}`],
      }),
    },
  }),
);
