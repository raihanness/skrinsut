# Skrinsut Cloud

Run a private screenshot gallery on your own server. Connect the Windows app and press **Ctrl+D** to upload a selection and copy its share link.

![Skrinsut Cloud showing four sample screenshots](../docs/gallery.png)

## Try it on Windows

Install Node.js 24 or newer. From a source checkout, double-click **Start Cloud.cmd** and leave the terminal open. On first run the launcher installs dependencies, creates the desktop settings if missing and opens a one-time sign-in link.

The local gallery is at [127.0.0.1:47831](http://127.0.0.1:47831). Local links only work on that PC. To sign in again, use the contents of `cloud/data/owner.key`. Press **Ctrl+C** in the terminal to stop the server.

## Self-hosting

Use the `cloud` directory from the source or extract the server archive from [Releases](https://github.com/raihanness/skrinsut/releases). Choose one of the setups below. Use your own hostname in place of `shots.example.com`.

### Docker with Caddy

Point your domain at the server and make ports 80 and 443 available to Caddy. Create a file named `.env` with `DOMAIN=shots.example.com`. From the directory containing `compose.yaml`, run

```sh
docker compose -f compose.yaml -f compose.https.yaml up -d --build
docker compose exec cloud cat /data/owner.key
```

### Existing reverse proxy

Set `PUBLIC_URL=https://shots.example.com` in `.env`. Run `docker compose up -d --build` and proxy the site root to `http://127.0.0.1:47831`. Keep the original Host and Authorization headers. Allow request bodies up to 20 MiB. Read the owner key with `docker compose exec cloud cat /data/owner.key`.

### Cloudflare Tunnel

If your connector runs in Docker, set `PUBLIC_URL` and `TUNNEL_NETWORK` in `.env`. Use the name of the external Docker network your connector already joins.

```dotenv
PUBLIC_URL=https://shots.example.com
TUNNEL_NETWORK=web-tunnel
```

Run `sh deploy-tunnel.sh`. Add a [published application route](https://developers.cloudflare.com/tunnel/get-started/) for your hostname, pointing to `http://skrinsut:47831`. Leave the path blank. The tunnel stack publishes no host ports. Use `docker exec skrinsut cat /data/owner.key` to read the key.

### Without Docker

Run `npm ci --omit=dev` with Node.js 24 or later. Set `PUBLIC_URL` in the process environment and run `npm start` behind an HTTPS proxy. The server listens on `127.0.0.1:47831` by default. Set `HOST`, `PORT` or `DATA_DIR` to override those defaults. The owner key is in the data directory.

## Protect owner sign-in

The server keeps `owner.key` and `upload.key` outside the web directory. It never sends the owner key to a visitor. Your browser sends the key when you sign in, so use HTTPS and a trusted device. Only a signed-in owner can download a desktop settings file. That file contains its upload token in plain text. For **My Desktop**, this is the original `upload.key` value until you regenerate it. Regenerating invalidates existing copies.

Use **Upload keys → Sign out all browsers** to end all gallery sessions, including yours. This leaves desktop uploads and shared links working. If an upload token leaks, regenerate or revoke that key separately.

### Optional Cloudflare Turnstile

1. [Create a Managed widget](https://developers.cloudflare.com/turnstile/get-started/widget-management/dashboard/) for your gallery hostname, such as `shots.example.com`. A Cloudflare Tunnel alone doesn't enable Turnstile.
2. Set `TURNSTILE_SITE_KEY` and `TURNSTILE_SECRET_KEY` using the widget's own credentials. With **Cloudflare Tunnel**, create `turnstile.env` beside `owner.key` in the private data volume. Use one `NAME=value` per line, only those two entries, and the same owner and permissions as `owner.key`. For regular Compose use the private `.env`, or set the variables in the Node process environment. The site key is public. Keep the secret on the server.
3. Recreate the gallery container or restart Node. Check in a private window that verification appears before the owner key form. Keep server access available while testing.

Skrinsut [checks the verification token with Cloudflare](https://developers.cloudflare.com/turnstile/get-started/server-side-validation/) and validates the hostname and action. A successful check allows one sign-in attempt within two minutes. The widget runs on a separate page. Shared links, password prompts and desktop uploads don't load it.

Turnstile is off when both environment variables are empty and `turnstile.env` is absent. A partial configuration prevents startup. To recover if verification is unavailable, remove the file or unset both variables and restart. The Windows **Start Cloud** launcher stays local and skips Turnstile.

## Connect the Windows app

1. Open your public URL and sign in with your owner key. Keep it private.
2. Choose **Connect desktop → Download settings**.
3. Right-click the Skrinsut tray icon and choose **Settings → Cloud → Import file**.
4. Select `Cloud.skrinsut`, check the address and optionally name the server. Click **Save**, then **OK** to select it. Delete the downloaded copy after import.

You can also choose **Add server** and enter the server address and its upload key. Use the site root, such as `https://shots.example.com`. HTTP works only on localhost or 127.0.0.1. Keep the owner key out of the desktop app.

Repeat for each server. Choose the **Upload server** in **Settings → Cloud** and click **OK** to switch the destination for **Ctrl+D**. Each profile remembers its own **Link expiry**. **Edit** and **Remove** change the selected profile on this PC. Use the gallery to revoke access.

Right-click Upload to choose another saved server for a single capture. In **Settings → Cloud**, turn on **Ask for a password before each upload** to protect a link as soon as it’s created. This needs Cloud 0.6 or later. Older servers reject the request. The desktop never falls back to an unprotected upload. The gallery owner can still manage the image.

The desktop stores upload keys in plain text in `%LOCALAPPDATA%\Skrinsut\cloud.ini` or `SkrinsutData\cloud.ini` in portable mode. Treat this file and downloaded settings as credentials. If an upload times out, check the gallery before retrying.

## Invite someone to upload

![Upload keys showing the storage limit, recent activity and status for each key](../docs/keys.png)

Sign in as the owner, open **Upload keys → Create key**, and give the key a name. Set a storage limit or expiration if you want. Download the settings and send `Cloud.skrinsut` privately. Your friend can import it in **Settings → Cloud** and use **Ctrl+D** right away. Anyone with a copy can upload and get share links. Only the owner can browse the gallery, edit screenshots or delete them.

Use **Manage** to see that key’s screenshots, change its limits or download the file again. **Disable** pauses uploads. **Regenerate** replaces the credential, so send the new file to its user. **Revoke** permanently retires the key. None of these actions remove existing screenshots or change their links.

The counter tracks successful uploads. The storage limit counts the PNGs and thumbnails currently stored for that key. Expired or deleted screenshots free space. A key’s expiration stops new uploads. Link expiration is separate.

Upgrading from v0.3 keeps your existing key as **My Desktop**. The gallery labels older images **Earlier uploads** and new browser uploads **Gallery**. Keep the database and both key files together when moving servers. Changing the owner key invalidates generated settings files. Avoid downgrading to v0.3 after disabling, rotating or revoking My Desktop because it accepts the original `upload.key`.

## Organize your gallery

- Click a star to pin a favorite at the top. Choose **Favorites** to see just those images.
- Use **Edit** to type a collection name or choose an existing one. Each screenshot can belong to one collection. Clear the name to remove it. Empty collections disappear.
- Click **Select** to organize, change expiration, download or permanently delete up to 100 screenshots at a time. ZIP downloads are limited to 64 MiB of PNGs.
- Open **Activity** for PNG and thumbnail storage, available disk space, and 30 days of upload and view counts in UTC. During an upgrade, upload history is initialized from images still in the gallery. Daily views start with Cloud 0.7. Daily totals keep counting events even if an image is later deleted. No external analytics service is required.
- **Markdown** copies an image embed for ordinary links. For protected and one-time images, it copies a link to the viewer.

## One-time links

Check **One-time link** when uploading through the gallery or in **Edit** before you share the URL. The visitor must click **Reveal screenshot**. Link previews, page loads and owner visits don't consume the link. You can also require a password. Direct PNG access is disabled for visitors.

The server marks the link used when it releases the PNG. A dropped connection can still use it up. Recipients can save the image once it opens. The original stays in your gallery until it expires or you delete it. Unchecking the option makes the same URL reusable. Avoid downgrading to a server older than 0.7 while these images exist, since older versions do not enforce this setting.

## Sharing and storage

- **Views** counts successful image loads on shared pages, starting when this version is installed. Refreshing the page can add a view. These counts exclude signed-in owner visits, thumbnails, direct PNG requests and failed unlocks. The total covers all current screenshots, including those hidden by a filter. Deleting or expiring an image removes its count. Only the owner sees the numbers. The counter stores no visitor IDs or IP addresses.
- Anyone with an unprotected link can see that image. Use **Edit** to set a password before sharing. The password also protects the direct PNG.
- Links last until you delete the image unless you set an expiration. **Settings → Cloud** sets the default for future uploads. Use the gallery to change individual links.
- Uploads can be PNG, JPEG or WebP up to 20 MiB and 40 megapixels. The server applies image orientation, strips embedded metadata such as EXIF and stores a PNG and thumbnail in SQLite. The gallery title can still include the original filename. Point at a shared image to inspect colors and click to copy HEX.
- Keep the data directory private. Stop the service before backing up the entire directory, including `owner.key` and `upload.key`. Docker keeps this directory at `/data` in a named volume. On a local install it defaults to `cloud/data`.
- The server runs as a single process. Owner sessions end after a day or a restart. Monitor disk usage. Avoid caching image responses or logging full share URLs on a proxy.

## Troubleshooting

Check `https://shots.example.com/health`. A working service returns `{"ok":true}`. If the server reports an address mismatch, check the public Host header against `PUBLIC_URL`. Use an origin without a trailing slash or path.

## Tests

Run `npm ci` and `npm test` in this directory. Set `TEST_DESKTOP=1` on a Windows development machine with Cargo on PATH to include the desktop suite. The integration test uploads both public and password-protected synthetic images to a temporary server on loopback port 48751.
