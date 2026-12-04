# SiDiagram

Collaborative database diagrams in DBML, built on [Laravel for Rust](https://github.com/laravel/rust).

- **Realtime collaboration**: Yjs documents merged server-side with `yrs`, relayed over Reverb presence channels (live cursors, avatars).
- **MCP server** at `POST /mcp` so AI assistants can read and edit diagrams with your permissions.
- **RBAC**: workspace roles (owner, admin, editor, viewer) plus per-diagram shares.
- **Auto arrange** lays tables out along their relationships (toolbar at the bottom of the canvas).
- Export SQL (MySQL, PostgreSQL, SQL Server, Oracle), DBML, PNG; import SQL.

## Run locally

Needs a MariaDB server (the default `.env.example` points at `root@127.0.0.1:3306`, Herd's default):

```sh
cp .env.example .env
mariadb -uroot -h127.0.0.1 -e "CREATE DATABASE sidiagram"
cargo run -- key:generate
cargo run -- migrate --seed   # test@example.com / password
npm install
```

Then run these three side by side:

```sh
cargo run                      # app on http://localhost:8000
npx vp dev                     # Vite
cargo run -- reverb:start      # websockets on :8080
```

## Production (Docker)

`docker-compose.prod.yml` runs the app, Reverb, MariaDB and Caddy. Caddy serves HTTPS for your domain and forwards websockets (`/app/*`) to Reverb, so browsers connect over `wss://` on port 443. Data lives in the `mariadb` volume.

```sh
cp .env.production.example .env.production   # set APP_DOMAIN, APP_KEY, DB_PASSWORD, REVERB_APP_*
docker compose -f docker-compose.prod.yml --env-file .env.production up -d --build
```

Point the domain's DNS at the server and open ports 80 and 443 first, so Caddy can get a certificate. The Reverb key and domain are baked into the frontend at build time, so rebuild after changing them. Migrations run when the app container starts.

## Connect an AI assistant

Create a token at **API tokens**, then:

```sh
claude mcp add --transport http sidiagram http://localhost:8000/mcp --header "Authorization: Bearer <token>"
```

Tools: `list_diagrams`, `get_diagram`, `create_diagram`, `edit_dbml`, `replace_dbml`, `set_table_position`.

## Checks

```sh
cargo test && cargo clippy --all-targets && npm run check && npm run build
```
