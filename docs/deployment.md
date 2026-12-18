# Deploying to Laravel Cloud

Gainsmith runs on [Laravel Cloud](https://laravel.com/cloud), which detects Laravel for Rust from the `laravel-rust` dependency in `Cargo.toml`. Cloud's own guide is the [Laravel Rust deploy guide](https://cloud.laravel.com/docs/deploy-guides/laravel-rust).

## What runs where

| Piece | On Cloud |
| --- | --- |
| Web server | The `gainsmith` binary, started by Cloud on the App cluster. Health checks hit `/up`. |
| Database | Serverless Postgres. Cloud sets `DATABASE_URL`; the `database-postgres` Cargo feature reads it. SQLite stays for local development and tests. |
| Migrations | Deploy command `gainsmith migrate --force`, run once per deploy. |
| Queue (`ProcessMessage`) | One queue worker background process on the App cluster, on the default `database` queue. |
| Scheduler (Check-ins every minute) | The App cluster's **Scheduler** toggle, which runs `gainsmith schedule:work`. The Check-ins task takes its locks in the `database` cache store, so a second instance never posts a Check-in twice. |
| Meal photos | A private Object Storage bucket set as the default disk. Cloud sets `FILESYSTEM_DISK` and `LARAVEL_CLOUD_DISK_CONFIG`; `src/photos.rs` needs no change. |
| Logs | Cloud sets `LOG_CHANNEL=laravel-cloud-socket`; logs show on the environment's Logs page. |

Members bring their own OpenRouter or DeepSeek keys (ADR 0001), so the server needs no AI secrets.

## Why these choices

- **Postgres, not SQLite.** Cloud's container disk resets on every deploy and wake, so a SQLite file would lose every Member. The `Rust on Postgres` CI job runs the whole suite against Postgres 17 so nothing SQLite-only slips in. Run it locally with `TEST_DATABASE_URL=postgres://… cargo test`.
- **A worker on the App cluster, not a managed queue.** Managed Flex queues stop a job after 90 seconds, and an agent reply with a slow model and a tool loop can run longer. The every-minute Check-ins already keep the app awake, so a worker on the App cluster costs nothing extra. To move to a managed queue later, add the `sqs` feature to `laravel-rust` and attach one; Cloud then sets `QUEUE_CONNECTION=cloud`.
- **No scale to zero.** The Check-ins task runs every minute, and Cloud wakes the app for it each time, so the app never sleeps. Leave **Scale to zero** off.

## Environment settings

Build commands (Cloud pre-fills these):

```sh
npm ci --audit false
npm run build

cargo build --release
```

Deploy commands:

```sh
gainsmith migrate --force
```

App cluster:

- **Scheduler**: on.
- **Background processes**: New background process, Queue worker, 1 process.
- **Scale to zero**: off.
- Health checks: startup and readiness on `/up`.

Resources to attach: a Serverless Postgres database and a private Object Storage bucket marked as the default disk.

Cloud sets `APP_ENV`, `APP_DEBUG=false`, `APP_URL` and its own `APP_KEY`. Never change that `APP_KEY` once Members exist: it encrypts the AI keys stored in `ai_connections`, so a new key makes every stored key unreadable and signs everyone out.

The first build compiles every dependency and takes about 6–7 minutes on 4 cores; Cloud allows 15 and caches crates for later builds.

## Agentation in preview environments

[Agentation](https://agentation.com) is a feedback toolbar for annotating the UI for coding agents. It shows on every page when `APP_ENV` is anything but `production`: `HandleInertiaRequests` shares an `agentation` flag and `resources/js/app.tsx` mounts the toolbar from it (and always under `npm run dev`). The toolbar's code is a separate chunk that production pages never load.

Cloud sets `APP_ENV=production` on every environment, previews included, so production needs nothing. To get the toolbar on pull request previews, add `APP_ENV=preview` to the preview automation's environment variables (**Settings > Preview environments**); custom variables override the ones Cloud injects. Any other name, such as `staging`, works too.

## Moving local data

Nothing local needs to move for a fresh launch. To carry over a local SQLite database, Cloud's [SQLite guide](https://cloud.laravel.com/docs/knowledge-base/sqlite) shows how to load it into Postgres with pgloader, and photos under `storage/app/private/photos` need copying into the bucket.
