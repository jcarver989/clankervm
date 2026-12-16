# clankervm CLI

`clankervm` deploys and runs AWS Lambda MicroVM images.

## Requirements

- AWS credentials available through the standard AWS SDK credential chain.
- A prepared image directory or ZIP file.
- An S3 artifact bucket and IAM roles for building and running MicroVMs.

## Create a project

```sh
clankervm init \
  --name my-runner \
  --region us-west-2 \
  --artifact-bucket "$BUCKET" \
  --build-role-arn "$BUILD_ROLE_ARN" \
  --execution-role-arn "$EXECUTION_ROLE_ARN"
```

This creates `clankervm.toml`. Pass `--force` to replace an existing file.

## Configuration

A project file with all supported settings:

```toml
[aws]
region = "us-west-2"
profile = "my-aws-profile"

[microvm]
name = "my-runner"

[microvm.image]
base-image = "al2023-1"
busy-timeout = "5m"
minimum-memory-mib = 512
os-capabilities = ["ALL"]
iam-role = "arn:aws:iam::123456789012:role/clankervm-build"
tags = ["team=platform"]

[microvm.image.artifact]
source = "."
s3-bucket = "my-artifact-bucket"
s3-prefix = "clankervm"

[microvm.image.network]
egress = "INTERNET_EGRESS"

[microvm.image.hooks]
port = 9000
ready-timeout = "5m"
validate-timeout = "5m"
run-timeout = "1m"
suspend-timeout = "30s"
terminate-timeout = "30s"

[microvm.image.hooks.ready]
command = ["/usr/local/bin/prepare-workspace", "--repository", "owner/repo"]
environment = ["WORKSPACE=/workspace/repo"]

[microvm.image.hooks.validate]
command = ["/usr/local/bin/check-workspace"]
environment = ["WORKSPACE=/workspace/repo"]

[microvm.image.hooks.terminate]
command = ["/usr/local/bin/notify", "terminated"]

[microvm.image.versions]
max = 10
wait-timeout = "1h"
build-retries = 2

[microvm.run]
iam-role = "arn:aws:iam::123456789012:role/clankervm-execution"
command = ["/usr/local/bin/my-job", "--job-id", "42"]
environment = ["LOG_LEVEL=info"]
max-duration = 3600

[microvm.run.network]
ingress = "NO_INGRESS"
egress = "INTERNET_EGRESS"

[microvm.run.logs]
group = "/my-runner/microvms"
since = "30m"
limit = 1000
```

- `microvm.run.network.ingress` takes one connector or a list, e.g. `["HTTP_INGRESS", "SHELL_INGRESS"]` to serve an application and expose the pty from the same MicroVM. `ALL_INGRESS` cannot be combined with other connectors: AWS launches such a MicroVM but refuses every token for it.
- Only `aws.region` and `microvm.name` are required to load a project.
- Command-line settings override TOML settings, e.g. `--artifact-bucket` overrides `microvm.image.artifact.s3-bucket`.
- Artifact sources are resolved relative to the project file, defaulting to `.`.

### Environment variables

Account-specific settings may reference environment variables as `${VAR}`, so
they can stay out of a committed project file:

```toml
[microvm.image]
iam-role = "arn:aws:iam::${AWS_ACCOUNT_ID}:role/clankervm-build"
```

- Expanded settings: `aws.profile`, `aws.expected-account-id`, `iam-role`, `tags`, `s3-bucket`, `s3-prefix` and `logs.group`. Everything else, including `command`, `environment` and `client`, is passed through verbatim.
- Referencing an unset variable is an error; substituted values are not expanded again.

## Multiple images

Use one configuration file per image:

```sh
clankervm --config images/agent.toml push
clankervm --config images/worker.toml run -- ./worker
```

## Push an image

Use `microvm.image.artifact.source`, or pass a directory or ZIP explicitly:

```sh
clankervm push
clankervm push path/to/prepared-directory
clankervm push path/to/image.zip
```

Override settings for one release:

```sh
clankervm push \
  --artifact-bucket "$BUCKET" \
  --build-role-arn "$BUILD_ROLE_ARN" \
  --base-image al2023-1 \
  --tag team=platform \
  --tag imageName=my-runner \
  --build-retries 2
```

### Initialize before snapshotting

`microvm.image.hooks.ready` optionally runs a command once when `clankervm-server`
starts during image creation. It uses the same command array and `KEY=VALUE`
environment list as `microvm.run`; commands are executed directly, not through a
shell. Use `["/bin/sh", "-c", "..."]` explicitly for shell syntax. Paths refer to
files inside the image, and the command inherits the server's working directory,
user, and environment. `AWS_REGION` and `AWS_DEFAULT_REGION` use the configured
region, including any `--region` override.

The server immediately returns HTTP 503 from `/ready` while initialization runs,
then HTTP 200 only after the command exits successfully. A spawn or command failure
stops the server with an error; polling does not retry the command. Runs are rejected
until initialization succeeds. Shutdown cancels initialization and waits for its
process group, using the same grace period as run commands.

Use this to clone a repository and install dependencies before AWS captures disk
and memory. The completed initialization is part of the snapshot and is not rerun
when that snapshot is restored. Without this table, readiness is immediate as before.
The existing `microvm.image.hooks.ready-timeout` (default `5m`, AWS range `1s`–`1h`)
and `--ready-timeout-seconds` still control AWS's readiness deadline.

This requires a server version supporting `CLANKERVM_READY_HOOK_PAYLOAD`; older
servers ignore the setting and must be upgraded. Push sends the command as JSON in
that image environment variable (maximum 4096 encoded bytes). Configuration changes
are sent on both image creation and updates; removing the table clears the setting.
Do not put secrets in this table: it is persisted in AWS image configuration and the
snapshot. Fetch narrowly scoped build credentials when needed and ensure neither
credentials nor per-run identity/state remain in disk or memory at readiness.
Runtime secrets should be fetched after restore.

### Validate after snapshot restoration

`microvm.image.hooks.validate` uses the same command array and environment list as
`ready`. It enables AWS's validate hook and sends the command in the image environment
variable `CLANKERVM_VALIDATE_HOOK_PAYLOAD` (maximum 4096 encoded bytes). Removing the
table disables the hook and removes its payload on the next push.

Unlike initialization, validation starts only on the first `/validate` request,
on the validation VM restored from the completed snapshot. Requests return HTTP 503
immediately while it runs, then HTTP 200 after successful completion. Repeated or
concurrent polls do not rerun the command. Failures stop the server without passing
validation. `/run` and validation cannot execute concurrently; normal runs do not
need to trigger validation. Shutdown cancels validation and cleans up its process group.

AWS enforces `microvm.image.hooks.validate-timeout` (default `5m`, range `1s`–`1h`);
`--validate-timeout-seconds` overrides it. The hook server adds no execution deadline.
Use validation for restore checks and representative warmup workloads. Its filesystem
changes are not saved back into the seed snapshot. The command inherits the server's
user/working directory and receives the configured AWS region, just like `ready`.
Do not put secrets in its configuration, which is stored with the image. Both the CLI
and the image's server binary must support validation.

### Run a command on final termination

`microvm.image.hooks.terminate` uses the same command and environment format as `ready`.
`push` stores it in `CLANKERVM_TERMINATE_HOOK_PAYLOAD` on the image. Leave credentials
in the run payload, not the image. Upgrade the server binary in the image as well as the CLI.

After a run has started, `/terminate` stops its process group before executing the command
once, even if the MicroVM is already suspended. Suspension and restart alone never trigger it.
The command receives the latest run environment, overridden by its own `environment` settings,
and the actual `AWS_LAMBDA_MICROVM_ID`. Allow time for both shutdown and cleanup within
`terminate-timeout` (default `30s`). See the [server lifecycle](../clankervm-server/README.md#final-termination).

### Restart the run command across suspension

Setting `microvm.image.hooks.suspend-timeout`, or `--suspend-timeout-seconds`, enables
AWS's suspend and resume hooks. `clankervm-server` stops the run command before the
MicroVM suspends and starts it again, with the same payload, when it resumes. The
image's server binary must support these hooks; an older server answers them with
HTTP 404.

## Check release status

```sh
clankervm status
clankervm status my-runner@42
clankervm status --wait my-runner@42
clankervm status --wait --timeout 10m my-runner@42
```

## List MicroVMs

Terminated MicroVMs are hidden unless `--all` or an explicit `--state` is used.

```sh
clankervm list
clankervm list --image my-runner
clankervm list --image my-runner --image-version 42
clankervm list --state RUNNING --state PENDING
clankervm list --state TERMINATED
clankervm --format json list --all
```

Available states: `PENDING`, `RUNNING`, `SUSPENDED`, `SUSPENDING`,
`TERMINATING`, and `TERMINATED`.

## Suspend and resume a MicroVM

Suspend a MicroVM and resume it later:

```sh
clankervm suspend microvm-0099
clankervm suspend microvm-0099 --wait --timeout 1m
clankervm resume microvm-0099
clankervm resume microvm-0099 --wait --timeout 1m
```
## Run a command

```sh
clankervm run -- /usr/local/bin/my-job --job-id 42
clankervm run --release my-runner@42 -- ./job
clankervm run --env LOG_LEVEL=debug --env DRY_RUN=false -- ./job
```

Use `microvm.run.command` when a command should be the default. A command after `--`
overrides it. Environment entries use `KEY=VALUE`. A MicroVM with the `SHELL_INGRESS`
connector and no command runs `sleep infinity`, so it stays up for its shell.

Useful run options:

```sh
clankervm run \
  --execution-role-arn "$EXECUTION_ROLE_ARN" \
  --max-duration 3600 \
  --ingress HTTP_INGRESS --ingress SHELL_INGRESS \
  --egress INTERNET_EGRESS \
  -- ./job
```

## Connect to an application

A `[microvm.run.connect.NAME]` table names an application a MicroVM serves and
the local client that talks to it:

```toml
[microvm.run.connect.aether]
port = 8080
protocol = "websocket"
path = "/"
timeout = "5m"
client = ["aether", "client", "{url}", "-H", "{auth-header}", "-H", "{port-header}"]
```

```sh
# Run the local client against a running MicroVM, retrying with fresh tokens
clankervm connect microvm-0099 aether

# Print the application's URL and headers, for a client that connects itself
clankervm --format json connect microvm-0099 aether --print-endpoint
```

`--print-endpoint` waits up to the connection's `timeout` for the MicroVM to
run, creates an auth token for the connection's port, and prints where to
connect instead of running the client:

```json
{"url":"wss://abc123.lambda-microvm.us-east-1.on.aws/","headers":{"X-aws-proxy-auth":"...","X-aws-proxy-port":"8080"}}
```

Send every header with the request. The token lasts an hour, so fetch a new
endpoint for each connection.

## Attach a shell

Run `shell` from an interactive terminal:

```sh
# Launch, attach, and terminate a MicroVM on exit
clankervm shell

# Attach to an existing SHELL_INGRESS MicroVM
clankervm shell microvm-0099

# Keep a launched MicroVM after detaching
clankervm shell --keep

# Choose the command launched in the MicroVM
clankervm shell -- htop
```

Press `Ctrl-]` to detach. A launched MicroVM gets the `SHELL_INGRESS` connector
on top of the configured ones and is terminated when the session ends unless
`--keep` is set. Attaching is interactive-only and cannot be combined with
`--format json`.

## Use from apps

Apps that open terminals and agents on remote machines, such as J Terminal and
the Aether desktop app, define each remote by the commands that list, launch,
change and reach its instances. `remote` prints what they read, whatever
`--format` says:

```sh
# The project's MicroVMs that have not been terminated
clankervm remote list
# {"instances":[{"id":"microvm-0099","state":"running","expires_at":"2026-08-25T01:00:00Z"}]}

# Launch a MicroVM as `run` would, and print its id
clankervm remote launch
```

A state is one of `starting`, `running`, `suspending`, `suspended` or
`stopping`, and `expires_at` is when the MicroVM reaches the project's
`max-duration`. Everything else the apps do runs the other commands as they
are, for example in `~/.config/clanker/remotes.json`:

```json
{
  "remotes": [
    {
      "name": "patchwave",
      "dir": "~/code/patchwave/clankers",
      "workspace": "~/code/patchwave",
      "list":    ["clankervm", "remote", "list"],
      "launch":  ["clankervm", "remote", "launch"],
      "suspend": ["clankervm", "suspend", "${ID}", "--wait"],
      "resume":  ["clankervm", "resume", "${ID}", "--wait"],
      "stop":    ["clankervm", "stop", "${ID}", "--wait"],
      "shell":   ["clankervm", "shell", "${ID}"],
      "logs":    ["clankervm", "logs", "${ID}", "--follow"],
      "acp":     { "websocket": ["clankervm", "--format", "json", "connect", "${ID}", "aether", "--print-endpoint"] }
    }
  ]
}
```

## Read logs

```sh
clankervm logs microvm-f4e3b5a1-3a16-3f63-8470-251708859820
clankervm logs microvm-f4e3b5a1-3a16-3f63-8470-251708859820 --follow
clankervm logs microvm-f4e3b5a1-3a16-3f63-8470-251708859820 --since 30m --limit 500
clankervm logs microvm-f4e3b5a1-3a16-3f63-8470-251708859820 --raw
clankervm logs microvm-f4e3b5a1-3a16-3f63-8470-251708859820 \
  --log-group /my-runner/microvms
```

Pass the complete `microvm-<UUID>` ID returned by `run` or `list`, not a log
stream name. 

`--follow` prints new events until Ctrl-C and cannot be combined with
`--format json`.  

## JSON output

Use the global option for machine-readable output:

```sh
clankervm --format json status
clankervm --format json list
clankervm --format json logs microvm-f4e3b5a1-3a16-3f63-8470-251708859820
```

Progress messages go to stderr. Run `clankervm COMMAND --help` for the complete
option list.
