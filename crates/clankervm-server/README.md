# ClankerVM Server

ClankerVM makes it a cinch to run a single, supervised command in a Lambda MicroVM, pass it some args + environment variables and let 'er rip -- e.g. a coding agent via `claude -p ...` equipped with a scoped `GITHUB_TOKEN`.

It's a small [Axum](https://github.com/tokio-rs/axum) HTTP server that runs in your AWS Lambda MicroVM. It handles [lifecycle hooks](https://docs.aws.amazon.com/lambda/latest/dg/microvms-launching.html#microvms-launching-lifecycle-hooks) for you. Install it in your image. Then launch your microVM with a `--run-hook-payload` that matches this JSON shape:

```json
{
  "command": "/path/to/executable",
  "args": ["arg1", "arg2"],
  "environment": { "NAME": "value" }
}
```

## Usage

### 1. Install the server and build your MicroVM image

Use the canonical [`examples/minimal/Dockerfile`](../../examples/minimal/Dockerfile) as a starting point. It selects the release artifact for the image architecture, verifies its SHA-256 checksum, and installs `clankervm-server` without requiring a Rust toolchain. Change its `CLANKERVM_SERVER_VERSION` argument to pin a different server release.

See [AWS docs](https://docs.aws.amazon.com/lambda/latest/dg/microvms-getting-started.html) for more details.

### 2. Run the MicroVM

```sh
RUN_HOOK_PAYLOAD='{
  "command": "/usr/local/bin/my-agent",
  "args": ["--task", "fix the tests"],
  "environment": {
    "WORKSPACE": "/workspace",
    "LOG_LEVEL": "info"
  }
}'

aws lambda-microvms run-microvm \
  --image-identifier "$IMAGE_ARN" \
  --execution-role-arn "$EXECUTION_ROLE_ARN" \
  --run-hook-payload "$RUN_HOOK_PAYLOAD"
```

## Replacing the run command

Launch a MicroVM without `--run-hook-payload` and the server accepts the run hook and waits.
Start a command later by sending the payload JSON above to `POST /clankervm/v1/restart` on the
hook port, through the MicroVM's ingress:

```sh
curl -X POST "https://$MICROVM_ENDPOINT/clankervm/v1/restart" \
  -H "X-aws-proxy-auth: $INGRESS_TOKEN" \
  -H "X-aws-proxy-port: 9000" \
  -H "Content-Type: application/json" \
  -d '{ "command": "/usr/local/bin/my-agent", "environment": { "SESSION_TOKEN": "..." } }'
```

A restart stops the running command's process group, if there is one, and starts the new
command, which is also the one a later resume starts. It returns HTTP 409 until the run hook
has arrived. Use it to hand a long-lived MicroVM a new command or new credentials, such as a
token that is reissued after every resume.

A MicroVM launched with a run payload stops when its command exits, including a command a
restart started. A MicroVM launched without one keeps running until it is terminated: a
command that exits or fails to start leaves the server waiting for the next restart.

## Pre-snapshot initialization

The CLI's `[microvm.image.hooks.ready]` table supplies an optional initialization
command via the `CLANKERVM_READY_HOOK_PAYLOAD` image environment variable. It contains
the same JSON shape as the run payload above. For manual use, set that variable when
creating/updating the image, or pass `--ready-hook-payload` to the server.

Initialization starts once when the server starts. `/ready` returns HTTP 503
immediately while it runs, then HTTP 200 after successful completion. A failed
initialization stops the server with a nonzero exit status. `/run` is unavailable
until initialization succeeds, and the later run command is still independent.
Shutdown signals and `/terminate` cancel initialization and wait for its process
group. The command inherits the server's user and working directory.

AWS snapshots the completed state, so restored MicroVMs do not repeat initialization.
Do not place secret values in image configuration or leave credentials or per-run
identities in the snapshotted state. With no ready payload, `/ready` retains its
immediate-success behavior. See the [AWS image lifecycle](https://docs.aws.amazon.com/lambda/latest/dg/microvms-images.html).

## Post-snapshot validation

The CLI's `[microvm.image.hooks.validate]` table supplies command JSON through
`CLANKERVM_VALIDATE_HOOK_PAYLOAD`; manual deployments can set that image environment
variable or pass `--validate-hook-payload`. The payload has the same shape as `ready`
and `run`. Without it, `/validate` returns 404.

The first `/validate` request starts the command once, after initialization succeeds.
The endpoint returns 503 immediately while validation runs and 200 after success;
concurrent/repeated polls never restart it. Failure stops the server with an error.
Validation and `/run` cannot execute concurrently, but a normal restored VM can run
without invoking validation. Shutdown signals and `/terminate` cancel its process
group. AWS enforces the validation deadline; the server does not add an execution timer.

Validation executes on a restored validation VM, not before the seed snapshot.
Use it to exercise snapshot retrieval and verify restore behavior, not to seed files
for future runs. Its configuration is persisted in the image: use secret references,
not secret values, just as for initialization.

## Final termination

Configure `[microvm.image.hooks.terminate]` with the CLI, or set
`CLANKERVM_TERMINATE_HOOK_PAYLOAD` or `--terminate-hook-payload` to the same JSON shape
as the run payload. Without a command, the server just stops the run as usual.

After `/run` (including a run in standby), `POST /terminate` waits for the current
process group to stop, then runs the command once before replying. Concurrent requests
share the result. A suspended MicroVM runs the command without restarting the workload.
Initialization, validation, suspend, restart, ordinary child exit and OS shutdown signals
do not trigger the command.

The command inherits the server environment plus the most recent run or restart payload's
environment, not changes made inside the child. Its own environment takes precedence except
for `AWS_LAMBDA_MICROVM_ID`, which the server sets. Use a trusted executable and supply
per-run credentials at runtime, not in the image. A failed command returns HTTP 500 and
stops the server with an error; the server does not retry it. AWS's termination deadline
covers both process shutdown (default grace period `20s`) and the hook. Keep the command
short and make external notifications idempotent. Abrupt VM loss can bypass the hook.

## Recipes

### Secrets

For sensitive secrets, rather than putting them directly into the `environment` section of your `--run-hook-payload`, you can: 

1. Put a reference to their name (e.g. a `SecretsManager` secret name or an SSM `SecureString` path) in the `args` or `environment` fields in the payload
2. Bake a `setup.sh` script into your microVM image that reads the secret names from the `args` or `environment` and uses the AWS CLI or SDK to fetch the secret values.
