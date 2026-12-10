$id-7212697547498397
title: CLI grant administration and web bootstrap
date: 2026/12/08
source: @ottojung
kind: requirement

Develop a CLI for managing the shared grant interface and installing the
static web administration interface. Both the CLI and web interface use
the same shared ordinary WASM programs and specified operations as every
other client, with the root token supplied by the operator for
administrative authority. Neither has a special WASM program or privileged
runtime endpoint. Do not introduce users/accounts or additional interface
features beyond the specification.
