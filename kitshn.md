# KitSHn Recipe

[![deployed with kitshn](https://raw.githubusercontent.com/Yarden-zamir/kitshn/main/assets/badge-deployed-with-kitshn.svg)](https://github.com/Yarden-zamir/kitshn)

This repository deploys with kitshn v3 (https://kitshn.yarden-zamir.com). GitHub Actions sends the source to kitshn. The kitshn daemon on the VPS builds and starts `compose.yml` in rootless Docker, and a Cloudflare tunnel sends each address to the socket of the app.

## Contract

- `kitshn.recipe.ts` (kitshn Recipe v4) declares one `compose` app and the preview Room. kitshn derives the Compose file, the hostnames and the machine label from its defaults.
- `.github/workflows/kitshn.yml` calls `kitshn-deploy.yml` (kitshn v3) of the kitshn repository. It needs `id-token: write`, because kitshn checks the GitHub OIDC token of the run.
- `compose.yml` defines the services. `site` binds `${KITSHN_DEFAULT_SOCKET}`, and the tunnel sends the address there.
- GitHub variables and secrets that start with `KITSHN_` become params without the prefix. A push reads the GitHub Environment `prod`, and a pull request reads `pr-<number>`. kitshn never passes `KITSHN_SSH_KEY`, `KITSHN_VPS_HOST` or `KITSHN_SSH_KNOWN_HOSTS` to the app.

## Operating This Deployment

- Production and previews run in the rootless Docker of the kitshn daemon user: `DOCKER_HOST=unix:///run/user/1000/docker.sock`. Each environment is a Compose project with the name `app-…` of its kitshn card. Only the daemon user reaches that socket.
- Agents read the logs with `kitshn logs app-tick3d-1404333575-prod --plugin compose --tail 50`. The command needs `KITSHN_SERVER`, `KITSHN_TOKEN` and control of the card. kitshn v3 has no `kitshn agent backup` or `kitshn agent restore`.
- KitSHn 1 is shut down. Its commands and its host Caddy are gone.
- Services publish no host ports. Reach them through the public address, or with `docker compose -p <project> exec`.
- The KitSHn 1 project `yarden-zamir-tick3d-prod` on system Docker is stopped. Its data stays in `/persistent/Yarden-zamir/tick3d/prod` and in its `sessions` volume, for a rollback. That copy stops at the takeover (2026-10-28 10:56 UTC). A rollback to it loses every game played on kitshn 2 since then. Before a rollback, copy the kitshn 2 `sessions` volume aside, so those games stay recoverable.

## This Recipe

- Services: `site` (Caddy that serves `dist/` on the KitSHn socket) and `api` (the Rust server of `rust/server`, serves `/api/*`). `api` keeps DuckDB at `/data/tick3d.duckdb` on the `sessions` volume. Each environment has its own volume.
- Environments: `prod` from a push to `main`, and an ephemeral `pr-<number>` for each pull request. A pull request with the label `no-preview` gets no preview.
- This recipe sets no preview CPU or memory limits. A preview can compete with production.
- Hostnames: `tick3d.yarden-zamir.com` for prod, `tick3d-pr-<number>.yarden-zamir.com` for previews. Both are public. The prod card and the previews sit in the Room `circle:everyone`, which has a full `view` Wire for `everyone` (`previews.suggest.room` in `kitshn.recipe.ts`).
- Variables: `KITSHN_GITHUB_CLIENT_ID`. Secrets: `KITSHN_GITHUB_CLIENT_SECRET`, `KITSHN_AUTH_SECRET`. Without all three, login is off. With only some, `api` stops at start.
- Google login needs the variable `KITSHN_GOOGLE_CLIENT_ID` and the secret `KITSHN_GOOGLE_CLIENT_SECRET`, from a Google Cloud OAuth client of the type "Web application". Its authorized JavaScript origin is `https://tick3d.yarden-zamir.com`, and its redirect URI is `https://tick3d.yarden-zamir.com/api/auth/google/callback`. Without both, the page offers only GitHub. With one of them, `api` stops at start. Google login needs the GitHub login settings too. The Android app needs no Android client, because it is the site in Chrome.
- Android purchase checks need `KITSHN_PLAY_SERVICE_ACCOUNT_JSON` in the `prod` environment. Set it from the service account JSON used by `PLAY_SERVICE_ACCOUNT_JSON`: `gh secret set KITSHN_PLAY_SERVICE_ACCOUNT_JSON --env prod --repo Yarden-zamir/tick3d < service-account.json`. KitSHn strips the prefix and Compose passes it to the API. Do not pass the upload signing key to the server. In Play Console, open tick3d → App integrity → Play Integrity API → Link a Cloud project. In that Cloud project, enable the Google Play Integrity API. The service account must belong to the linked project. Leave response encryption managed by Google. Without credentials, proof submission fails closed; the rest of the game stays available.
- Apple purchase checks need the repository variables `KITSHN_APPLE_BUNDLE_ID` (the same value as `IOS_BUNDLE_ID`) and `KITSHN_APPLE_APP_ID` (App Store Connect → Apps → tick3d → App Information → Apple ID). No Apple private key is needed to verify a signed app transaction. The server uses Apple's public root and the App Store Server Library with online certificate checks. It accepts Production and signed Sandbox transactions while TestFlight stays invite only. Revisit this when the TestFlight link becomes public.
- Secret `KITSHN_TESTER_CODES`, in the GitHub Environment `prod` only, so previews never get it: the Google Play promo codes of `/share`, one entry per line or comma. Set it with `gh secret set KITSHN_TESTER_CODES --env prod --repo Yarden-zamir/tick3d < file`. An entry is `CODE` (free) or `CODE=Name` (given out already, to Name). A bad entry stops `api` at start. Only prod reads it. At start, `api` adds the codes that it does not hold yet, and a known code keeps its row.
- `testing.tick3d.yarden-zamir.com` does not answer since the KitSHn 1 shutdown. kitshn cannot serve it: an address is the apex or one name under a zone, so that Universal SSL covers it (K-817). Yarden let it go on 2026-11-01: the address is `https://tick3d.yarden-zamir.com/share`. `/testing` redirects to `/share` on every environment (`container/Caddyfile`). This keeps the links from before the rename working.
- Previews have no login: the account cookie is for `tick3d.yarden-zamir.com` and its subdomains, and a preview address is not one of them. Only prod calls GitHub for the preview list.
- A deploy stops the app for a short time. kitshn builds first, then stops the containers, starts the new ones and waits for the socket. In that time, kitshn holds GET, HEAD and OPTIONS requests and WebSocket reconnects until the app answers (kitshn#277): on 2026-11-08, one request waited 8 to 19 s at the switch, and no offline page (503) showed. A POST in that time can still get the offline page. While only `api` restarts, `container/Caddyfile` holds the `/api/*` requests. `api` answers the requests that run before it stops (rust/server/src/main.rs).
- A deploy job that fails because of kitshn or the network (a dropped status read, a time-out, a 5xx answer) runs once more by itself (`.github/workflows/kitshn-retry.yml`). A build or app failure does not.
- DuckDB allows one process. Stop `api` before you query the database by hand, then start it again.

## Session recovery

Set `CARD` to the tick3d card ID. Before deployment, compare its Actions with the recipe and check `kitshn op actions.schedules "{\"cardId\":\"$CARD\"}"`.
A Compose deployment replaces the whole Action list. Include any extra Actions and schedules that you need in the recipe first.

The manual `sessions` Action requires `control`. It runs in `api` and accepts two modes.

```sh
kitshn do "$CARD" sessions mode=save
kitshn do "$CARD" sessions mode=verify
```

- `save` asks the server through a private Unix socket to write changed sessions and pending results, then checkpoint DuckDB. The same store job copies the database to `/data/tick3d.backup.duckdb` on the existing `sessions` volume. Writes wait during the copy. The previous copy stays in place until the new one is complete. The automatic minute and shutdown writes still run.
- `verify` opens the copy read-only and parses every saved session with the server decoder. It prints only the session count. It does not verify other tables or replace any live data.

Confirm that the administrator enabled Kitshn backups. Allow disk space for the live database, the previous copy and a new copy.
Kitshn calls `save` before it backs up the volume. A local copy alone gives no off-machine protection.
Start a backup with `kitshn op backup.run "{\"cardId\":\"$CARD\"}"`. Check for success with `kitshn op backup.list "{\"cardId\":\"$CARD\"}"`.

For backups from this recipe, recover from the complete copy. Older backups can lack that file.

1. Block public traffic before a restore. Select the sessions volume from the recorded backup paths. Kitshn restarts the services after it restores the volume.
2. Stop `api`. Keep the restored database and any WAL together in a separate private directory.
3. On the volume, copy `tick3d.backup.duckdb` to `tick3d.duckdb`. Preserve ownership and permissions. The live file can change during a backup. Kitshn does not promote the copy on restore.
4. Start `api`, run `verify` and check a game through the app. Reconcile later deletions and account changes before you reopen traffic.

## Badge

The badge above shows that this repo deploys with KitSHn. For the state of the latest `prod`
deploy in the README, use this line.

```markdown
[![kitshn prod](https://img.shields.io/github/deployments/Yarden-zamir/tick3d/prod?label=kitshn%20%C2%B7%20prod&labelColor=2F3532&logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAxNCAxNCI+PGcgZmlsbD0iI2ZmZiI+PHJlY3QgeD0iNiIgeT0iMS4yIiB3aWR0aD0iMiIgaGVpZ2h0PSIxLjYiIHJ4PSIwLjUiLz48cmVjdCB4PSIyLjIiIHk9IjMuNCIgd2lkdGg9IjkuNiIgaGVpZ2h0PSIxLjUiIHJ4PSIwLjc1Ii8+PHJlY3QgeD0iMyIgeT0iNS42IiB3aWR0aD0iOCIgaGVpZ2h0PSI2LjYiIHJ4PSIxLjYiLz48cmVjdCB4PSIwLjgiIHk9IjYuOCIgd2lkdGg9IjIuNCIgaGVpZ2h0PSIxLjQiIHJ4PSIwLjciLz48cmVjdCB4PSIxMC44IiB5PSI2LjgiIHdpZHRoPSIyLjQiIGhlaWdodD0iMS40IiByeD0iMC43Ii8+PC9nPjwvc3ZnPgo=)](https://tick3d.yarden-zamir.com)
```

## Origin

- Generated from: https://github.com/Yarden-zamir/kitshn/blob/d266328205603dfddffc27c7ac5d42051883d0b0/src/kitshn/repo_init.py
- KitSHn commit: `d266328205603dfddffc27c7ac5d42051883d0b0`
