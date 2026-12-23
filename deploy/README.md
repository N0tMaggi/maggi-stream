# Deployment

maggi-stream is one Node process in front of one Jellyfin server. It stores
nothing on disk. Viewers need HTTPS: the session cookie is only sent over a
secure connection, and browsers only offer WebGPU there.

## Settings

| Variable | Default | Meaning |
|---|---|---|
| `JELLYFIN_URL` | required | Address of Jellyfin as seen from this process, including a base path if you use one |
| `SESSION_SECRET` | required | At least 32 characters, from `openssl rand -hex 32`. A new value signs everybody out |
| `TRUSTED_PROXIES` | `0` | Number of reverse proxies in front of the app. With a wrong value the sign-in limit counts the wrong address |
| `HOST`, `PORT` | `127.0.0.1`, `3080` | Listen address |
| `SESSION_DAYS` | `30` | Lifetime of a session, renewed while it is in use |
| `WEB_ROOT` | `apps/web/dist` | Folder with the web build |
| `DEV_INSECURE_COOKIE` | `0` | `1` allows sign-in over plain http. Local development only, needs a loopback `HOST` |

The process refuses to start with invalid settings and says what is wrong.

## a) Docker

```sh
cp .env.example .env     # fill in JELLYFIN_URL and SESSION_SECRET
chmod 600 .env
docker compose up -d --build
curl http://127.0.0.1:3080/healthz
```

- `127.0.0.1` in `JELLYFIN_URL` would be the container itself. If Jellyfin runs
  on the host, use `http://host.docker.internal:8096`. If it runs in Docker, put
  both into one network and use its service name.
- The port is only published on the loopback interface. Add a reverse proxy, for
  example the nginx configuration below, and keep `TRUSTED_PROXIES=1`.
- Update with `git pull && docker compose up -d --build`.

## b) systemd and nginx

Needs Node 24 or newer.

```sh
sudo git clone <repository> /opt/maggi-stream
cd /opt/maggi-stream
sudo npm ci --ignore-scripts
sudo npm run build

sudo install -m 600 .env.example /etc/maggi-stream.env
sudoedit /etc/maggi-stream.env

sudo cp deploy/maggi-stream.service /etc/systemd/system/
sudo systemctl enable --now maggi-stream
journalctl -u maggi-stream -f
```

Then copy [`nginx.conf`](nginx.conf) to `/etc/nginx/conf.d/maggi-stream.conf`,
adjust the domain and the certificate, and run `nginx -t && systemctl reload nginx`.
Response buffering is off in it: otherwise nginx writes whole films to its disk.

## Jellyfin

- Conversion runs on the Jellyfin server. Enable hardware acceleration there
  (Dashboard, Playback, Transcoding), for example NVENC on an NVIDIA card.
- Jellyfin sees every viewer with the address of this server. The bitrate limit
  for remote clients therefore does not apply if that address is local.
- Jellyfin itself does not have to be reachable from the internet.

## Logs

One JSON object per line on standard output, without queries, names or tokens.
Failed sign-ins are logged as `"message":"sign-in failed"` with the `ip`, which
tools such as fail2ban can use.
