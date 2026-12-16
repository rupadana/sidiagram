# SiDiagram

Collaborative database diagrams in DBML, Mermaid diagrams and sketches, built on [Laravel for Rust](https://github.com/laravel/rust).

![A DBML schema next to its tables, grouped into frames with notes](docs/screenshots/dbml.png)

| Mermaid diagrams | Drawings | Your diagrams |
| --- | --- | --- |
| ![A Mermaid sequence diagram next to its source](docs/screenshots/mermaid.png) | ![A hand-drawn release flowchart](docs/screenshots/drawing.png) | ![The diagrams grid with live previews](docs/screenshots/diagrams.png) |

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

Every push to `main` that passes CI publishes `ghcr.io/rupadana/sidiagram` with the tags `latest` and `sha-<commit>`. The image holds no domain or keys; it reads them from the environment at runtime.

`docker-compose.prod.yml` runs that image (app on port 18000, Reverb on 18080) and MariaDB, behind your own reverse proxy that serves HTTPS:

- `https://APP_DOMAIN/` → `http://<host>:18000`
- `https://APP_DOMAIN/app/` → `http://<host>:18080` with websocket upgrade

Allow only the proxy's IP to reach ports 18000 and 18080. The app trusts `X-Forwarded-*` from private networks (`src/app.rs`). Data lives in the `mariadb` volume.

```sh
cp .env.production.example .env.production   # set APP_DOMAIN, APP_KEY, DB_PASSWORD, REVERB_APP_*
docker login ghcr.io                          # the package is private: use a token with read:packages
docker compose -f docker-compose.prod.yml --env-file .env.production pull
docker compose -f docker-compose.prod.yml --env-file .env.production up -d
```

Migrations run when the app container starts. To deploy a new version, run `pull` and `up -d` again; to roll back, set `IMAGE_TAG=sha-<commit>`.

## Connect an AI assistant

Create a token at **API tokens**, then:

```sh
claude mcp add --transport http sidiagram http://localhost:8000/mcp --header "Authorization: Bearer <token>"
```

Diagrams are either **Default** (DBML tables on a canvas) or **Mermaid** (any Mermaid diagram, drawn from its source); pick one when creating a diagram, or pass `kind` to `create_diagram`.

Diagram tools: `list_diagrams`, `get_diagram`, `create_diagram`, `edit_dbml`, `replace_dbml`, `set_table_positions`, `arrange_tables`, `add_canvas_items`, `update_canvas_items`, `delete_canvas_items` (frames and sticky notes).
Drawing tools: `list_drawings`, `get_drawing`, `create_drawing`, `add_drawing_elements`, `update_drawing_elements`, `delete_drawing_elements`.
Each token's permissions decide which of these an assistant sees.

## Checks

```sh
cargo test && cargo clippy --all-targets && npm run check && npm run build
```
