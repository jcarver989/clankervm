# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.12](https://github.com/jcarver989/clankervm/compare/clankervm-v0.1.11...clankervm-v0.1.12) - 2026-12-16

### Added

- support a final MicroVM termination hook ([#34](https://github.com/jcarver989/clankervm/pull/34))

## [0.1.11](https://github.com/jcarver989/clankervm/compare/clankervm-v0.1.10...clankervm-v0.1.11) - 2026-11-17

### Added

- skip publishing an unchanged image with push --skip-unchanged ([#28](https://github.com/jcarver989/clankervm/pull/28))

## [0.1.10](https://github.com/jcarver989/clankervm/compare/clankervm-v0.1.9...clankervm-v0.1.10) - 2026-11-10

### Added

- stop the run command on suspend and restart it on resume ([#24](https://github.com/jcarver989/clankervm/pull/24))

## [0.1.9](https://github.com/jcarver989/clankervm/compare/clankervm-v0.1.8...clankervm-v0.1.9) - 2026-11-03

### Added

- *(cli)* expand environment variables in project files ([#21](https://github.com/jcarver989/clankervm/pull/21))
- *(cli)* remote commands for apps, connect --print-endpoint, multiple ingress connectors ([#20](https://github.com/jcarver989/clankervm/pull/20))
- *(cli)* add standalone image version pruning ([#19](https://github.com/jcarver989/clankervm/pull/19))

## [0.1.8](https://github.com/jcarver989/clankervm/compare/clankervm-v0.1.7...clankervm-v0.1.8) - 2026-10-05

### Fixed

- *(cli)* safely prune unused image versions ([#16](https://github.com/jcarver989/clankervm/pull/16))

## [0.1.7](https://github.com/jcarver989/clankervm/compare/clankervm-v0.1.6...clankervm-v0.1.7) - 2026-09-29

### Added

- *(cli)* make image pushes resilient to build failures and busy images ([#15](https://github.com/jcarver989/clankervm/pull/15))

## [0.1.6](https://github.com/jcarver989/clankervm/compare/clankervm-v0.1.5...clankervm-v0.1.6) - 2026-09-19

### Added

- *(clankervm-cli)* add suspend and resume commands ([#13](https://github.com/jcarver989/clankervm/pull/13))

## [0.1.5](https://github.com/jcarver989/clankervm/compare/clankervm-v0.1.4...clankervm-v0.1.5) - 2026-09-15

### Fixed

- retry pruning while image updates ([#10](https://github.com/jcarver989/clankervm/pull/10))

## [0.1.4](https://github.com/jcarver989/clankervm/compare/clankervm-v0.1.3...clankervm-v0.1.4) - 2026-09-15

### Added

- Named connections ([#9](https://github.com/jcarver989/clankervm/pull/9))

## [0.1.3](https://github.com/jcarver989/clankervm/compare/clankervm-v0.1.2...clankervm-v0.1.3) - 2026-09-11

### Added

- Better logs command and lower latency in shell sessions  ([#5](https://github.com/jcarver989/clankervm/pull/5))

## [0.1.2](https://github.com/jcarver989/clankervm/compare/clankervm-v0.1.1...clankervm-v0.1.2) - 2026-09-11

### Added

- Add support for shell, logs, build image hooks and more.  ([#4](https://github.com/jcarver989/clankervm/pull/4))

## [0.1.1](https://github.com/jcarver989/clankervm/compare/clankervm-v0.1.0...clankervm-v0.1.1) - 2026-08-28

### Other

- Pass env vars to run
- Support setting command in run toml config
- Surface error messages
- *(cli)* Support aws profiles

## [0.1.0](https://github.com/jcarver989/clankervm/releases/tag/clankervm-v0.1.0) - 2026-08-28

### Other

- cleanup unecessary code and reduce verbosity
- cleanup cli crate code
- cleanups -- introduce an arn and tag type
- shuffle types around
- stash wip
- configure publishing
- stash wip
